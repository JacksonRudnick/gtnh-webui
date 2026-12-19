package com.jacksonr.gtnhwebui.ingest;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertFalse;
import static org.junit.Assert.assertTrue;

import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;

import org.junit.Test;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.jacksonr.gtnhwebui.data.ItemMetadata;
import com.jacksonr.gtnhwebui.scan.ContainerContents;

public class IngestWorkerTest {

    private static final class FakeTransport implements IngestTransport {

        final BlockingQueue<String> sent = new LinkedBlockingQueue<String>();
        final BlockingQueue<Integer> responses = new LinkedBlockingQueue<Integer>();

        @Override
        public int post(String json) throws Exception {
            sent.put(json);
            return responses.take();
        }
    }

    private static Map<String, Long> items(String key, long count) {
        Map<String, Long> map = new LinkedHashMap<String, Long>();
        map.put(key, count);
        return map;
    }

    private static Map<String, ContainerContents> containers(long iron) {
        Map<String, ContainerContents> map = new LinkedHashMap<String, ContainerContents>();
        ContainerContents record = new ContainerContents(
            "0:1:64:2",
            "vanilla_chest",
            items("minecraft:iron_ingot:0", iron),
            "chunkA");
        map.put(record.id, record);
        return map;
    }

    private static Map<String, ItemMetadata> metadata() {
        Map<String, ItemMetadata> map = new LinkedHashMap<String, ItemMetadata>();
        map.put(
            "minecraft:iron_ingot:0",
            new ItemMetadata("minecraft:iron_ingot:0", "Iron Ingot", Collections.<String>emptyList()));
        return map;
    }

    private static IngestSnapshot snapshot(long iron, long timeMillis) {
        return new IngestSnapshot(
            containers(iron),
            metadata(),
            Collections.<String, String>emptyMap(),
            Collections.<String, Long>emptyMap(),
            false,
            1,
            timeMillis);
    }

    private static JsonObject parse(String json) {
        return new JsonParser().parse(json)
            .getAsJsonObject();
    }

    private static long ironCount(String json) {
        JsonObject container = parse(json).get("containers")
            .getAsJsonArray()
            .get(0)
            .getAsJsonObject();
        return container.get("items")
            .getAsJsonArray()
            .get(0)
            .getAsJsonObject()
            .get("count")
            .getAsLong();
    }

    private static void awaitStatus(IngestWorker worker, IngestStatus.State state, int round, int httpStatus)
        throws InterruptedException {
        long deadline = System.currentTimeMillis() + 2000L;
        while (System.currentTimeMillis() < deadline) {
            IngestStatus status = worker.status();
            if (status.state == state && status.round == round && status.httpStatus == httpStatus) {
                return;
            }
            Thread.sleep(5L);
        }
        IngestStatus last = worker.status();
        assertEquals(state, last.state);
        assertEquals(round, last.round);
        assertEquals(httpStatus, last.httpStatus);
    }

    @Test
    public void failedAndConflictResponsesUpdateStatusAndForceFullNext() throws Exception {
        FakeTransport transport = new FakeTransport();
        IngestWorker worker = new IngestWorker(new IngestProtocol("b7c1"), transport);
        worker.start();
        try {
            worker.submit(snapshot(100, 1000L));
            String first = transport.sent.poll(2, TimeUnit.SECONDS);
            assertTrue(
                parse(first).get("full")
                    .getAsBoolean());
            transport.responses.put(200);
            awaitStatus(worker, IngestStatus.State.OK, 1, 200);

            worker.submit(snapshot(90, 2000L));
            String second = transport.sent.poll(2, TimeUnit.SECONDS);
            assertFalse(
                parse(second).get("full")
                    .getAsBoolean());
            transport.responses.put(503);
            awaitStatus(worker, IngestStatus.State.UNREACHABLE, 2, 503);

            worker.submit(snapshot(80, 3000L));
            String third = transport.sent.poll(2, TimeUnit.SECONDS);
            assertTrue(
                parse(third).get("full")
                    .getAsBoolean());
            transport.responses.put(200);
            awaitStatus(worker, IngestStatus.State.OK, 3, 200);

            worker.submit(snapshot(70, 4000L));
            String fourth = transport.sent.poll(2, TimeUnit.SECONDS);
            assertFalse(
                parse(fourth).get("full")
                    .getAsBoolean());
            transport.responses.put(409);
            awaitStatus(worker, IngestStatus.State.UNREACHABLE, 4, 409);

            worker.submit(snapshot(60, 5000L));
            String fifth = transport.sent.poll(2, TimeUnit.SECONDS);
            assertTrue(
                parse(fifth).get("full")
                    .getAsBoolean());
            transport.responses.put(200);
            awaitStatus(worker, IngestStatus.State.OK, 5, 200);
        } finally {
            worker.stop();
        }
    }

    @Test
    public void slowSendKeepsOnlyLatestPendingSnapshot() throws Exception {
        FakeTransport transport = new FakeTransport();
        IngestWorker worker = new IngestWorker(new IngestProtocol("b7c1"), transport);
        worker.start();
        try {
            worker.submit(snapshot(100, 1000L));
            String first = transport.sent.poll(2, TimeUnit.SECONDS);
            assertEquals(100, ironCount(first));

            worker.submit(snapshot(200, 2000L));
            worker.submit(snapshot(300, 3000L));
            transport.responses.put(200);

            String second = transport.sent.poll(2, TimeUnit.SECONDS);
            assertEquals(300, ironCount(second));
            transport.responses.put(200);
            awaitStatus(worker, IngestStatus.State.OK, 2, 200);

            List<String> remaining = new ArrayList<String>();
            transport.sent.drainTo(remaining);
            assertTrue(remaining.isEmpty());
            assertFalse(first.equals(second));
        } finally {
            worker.stop();
        }
    }
}
