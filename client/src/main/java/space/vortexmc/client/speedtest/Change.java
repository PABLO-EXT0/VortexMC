package space.vortexmc.client.speedtest;

/** One step on a knob: from one level to another. Levels are described by {@link Knob}. */
public record Change(Knob knob, int from, int to) {
}
