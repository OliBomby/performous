#!/usr/bin/env python3
"""Deterministic operation-order model for synchronous and worker texture loads."""
from threading import Event, Thread


def sync_case():
    release = Event()
    events = []

    def delayed_read():
        events.append("decode-start")
        release.wait()
        events.append("decode-finish")

    releaser = Thread(target=release.set)
    releaser.start()
    delayed_read()  # UI thread is inside the read/decode call.
    events.append("ui-tick")
    releaser.join()
    return events


def worker_case():
    started, release, finished = Event(), Event(), Event()
    events = []

    def delayed_read():
        events.append("decode-start")
        started.set()
        release.wait()
        events.append("decode-finish")
        finished.set()

    worker = Thread(target=delayed_read)
    worker.start()
    started.wait()
    events.append("ui-tick")
    release.set()
    finished.wait()
    events.append("main-thread-apply")
    worker.join()
    return events


sync = sync_case()
worker = worker_case()
assert sync == ["decode-start", "decode-finish", "ui-tick"]
assert worker == ["decode-start", "ui-tick", "decode-finish", "main-thread-apply"]
print("sync: " + " -> ".join(sync))
print("worker: " + " -> ".join(worker))
