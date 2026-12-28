package space.vortexmc.android;

import java.io.IOException;

/** Cooperative stop before publication. Never block the serial library worker while paused. */
final class CatalogTransfer {
    interface Listener { void report(String detail, long done, long size); }
    static final class Paused extends IOException {
        Paused() { super("Transfer stopped before installation"); }
    }
    private final Listener listener;
    private volatile boolean stopped;
    private long last;
    private final Runnable checkCancellation;
    CatalogTransfer(Listener listener) { this(listener,()->{}); }
    CatalogTransfer(Listener listener, Runnable checkCancellation) {
        this.listener=listener;
        this.checkCancellation=checkCancellation;
    }
    void pause() { stopped = true; }
    void check() throws Paused { checkCancellation.run(); if (stopped) throw new Paused(); }
    void progress(String detail, long done, long size) throws Paused {
        check();
        long now = System.nanoTime();
        if (done == 0 || done == size || now - last >= 150_000_000L) {
            last = now;
            listener.report(detail, done, size);
        }
    }
}
