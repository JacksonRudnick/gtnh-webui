FROM python:3-slim

WORKDIR /app
COPY tools/receiver.py /app/receiver.py

EXPOSE 8787
CMD ["python", "-u", "/app/receiver.py"]
