package com.jacksonr.gtnhwebui.ingest;

public final class IngestWorker {

    private final IngestProtocol protocol;
    private final IngestTransport transport;
    private final Object lock = new Object();

    private IngestSnapshot pending;
    private boolean forceFullNext;
    private boolean stopped;
    private Thread thread;
    private volatile IngestStatus status = IngestStatus.starting();

    public IngestWorker(IngestProtocol protocol, IngestTransport transport) {
        this.protocol = protocol;
        this.transport = transport;
    }

    public void start() {
        Thread worker = new Thread(new Runnable() {

            @Override
            public void run() {
                runLoop();
            }
        }, "gtnhwebui-ingest");
        worker.setDaemon(true);
        synchronized (lock) {
            if (stopped) {
                return;
            }
            thread = worker;
        }
        worker.start();
    }

    public void submit(IngestSnapshot snapshot) {
        synchronized (lock) {
            if (stopped) {
                return;
            }
            pending = snapshot;
            lock.notifyAll();
        }
    }

    public void requestFull() {
        synchronized (lock) {
            if (!stopped) {
                forceFullNext = true;
            }
        }
    }

    public void stop() {
        Thread worker;
        synchronized (lock) {
            stopped = true;
            pending = null;
            lock.notifyAll();
            worker = thread;
        }
        if (worker != null) {
            worker.interrupt();
            try {
                worker.join(1000L);
            } catch (InterruptedException e) {
                Thread.currentThread()
                    .interrupt();
            }
        }
    }

    public IngestStatus status() {
        return status;
    }

    private void runLoop() {
        while (true) {
            IngestSnapshot snapshot;
            synchronized (lock) {
                while (pending == null && !stopped) {
                    try {
                        lock.wait();
                    } catch (InterruptedException e) {
                        if (stopped) {
                            return;
                        }
                    }
                }
                if (stopped) {
                    return;
                }
                snapshot = pending;
                pending = null;
                if (forceFullNext) {
                    forceFullNext = false;
                    protocol.forceFull();
                }
            }

            IngestPost post = protocol.nextPost(snapshot);
            long lastOk = status.lastOkMillis;
            try {
                int code = transport.post(post.json);
                if (code == 409) {
                    protocol.onResult(post, IngestProtocol.Outcome.CONFLICT);
                    status = IngestStatus.unreachable(post.round, 409, lastOk);
                } else if (code >= 200 && code < 300) {
                    protocol.onResult(post, IngestProtocol.Outcome.ACCEPTED);
                    status = IngestStatus.ok(post.round, System.currentTimeMillis());
                } else {
                    protocol.onResult(post, IngestProtocol.Outcome.FAILED);
                    status = IngestStatus.unreachable(post.round, code, lastOk);
                }
            } catch (Exception e) {
                if (stopped) {
                    return;
                }
                protocol.onResult(post, IngestProtocol.Outcome.FAILED);
                status = IngestStatus.unreachable(post.round, 0, lastOk);
            }
        }
    }
}
