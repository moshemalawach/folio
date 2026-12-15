#[cfg(feature = "geometry-probe")]
use std::cell::Cell;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProbeSnapshot {
    pub payload_decodes: u64,
    pub evaluations: u64,
    pub objects_computed: u64,
    pub objects_cached: u64,
    pub display_list_builds: u64,
    pub draw_calls: u64,
}

#[cfg(feature = "geometry-probe")]
thread_local! {
    static COUNTERS: Cell<ProbeSnapshot> = const { Cell::new(ProbeSnapshot {
        payload_decodes: 0,
        evaluations: 0,
        objects_computed: 0,
        objects_cached: 0,
        display_list_builds: 0,
        draw_calls: 0,
    }) };
}

#[cfg(feature = "geometry-probe")]
fn bump(update: impl FnOnce(&mut ProbeSnapshot)) {
    COUNTERS.with(|cell| {
        let mut snapshot = cell.get();
        update(&mut snapshot);
        cell.set(snapshot);
    });
}

#[cfg(feature = "geometry-probe")]
pub fn reset() {
    COUNTERS.with(|cell| cell.set(ProbeSnapshot::default()));
}

#[cfg(not(feature = "geometry-probe"))]
pub fn reset() {}

#[cfg(feature = "geometry-probe")]
pub fn snapshot() -> ProbeSnapshot {
    COUNTERS.with(Cell::get)
}

#[cfg(not(feature = "geometry-probe"))]
pub fn snapshot() -> ProbeSnapshot {
    ProbeSnapshot::default()
}

#[cfg(feature = "geometry-probe")]
pub fn record_payload_decode() {
    bump(|snapshot| snapshot.payload_decodes += 1);
}

#[cfg(not(feature = "geometry-probe"))]
pub fn record_payload_decode() {}

#[cfg(feature = "geometry-probe")]
pub fn record_evaluation() {
    bump(|snapshot| snapshot.evaluations += 1);
}

#[cfg(not(feature = "geometry-probe"))]
pub fn record_evaluation() {}

#[cfg(feature = "geometry-probe")]
pub fn record_objects(computed: usize, cached: usize) {
    bump(|snapshot| {
        snapshot.objects_computed += computed as u64;
        snapshot.objects_cached += cached as u64;
    });
}

#[cfg(not(feature = "geometry-probe"))]
pub fn record_objects(_computed: usize, _cached: usize) {}

#[cfg(feature = "geometry-probe")]
pub fn record_display_list_build() {
    bump(|snapshot| snapshot.display_list_builds += 1);
}

#[cfg(not(feature = "geometry-probe"))]
pub fn record_display_list_build() {}

#[cfg(feature = "geometry-probe")]
pub fn record_draw_call() {
    bump(|snapshot| snapshot.draw_calls += 1);
}

#[cfg(not(feature = "geometry-probe"))]
pub fn record_draw_call() {}
