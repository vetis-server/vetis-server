use opentelemetry::global;

pub(super) fn init() {
    let meter = global::meter("vetis");
}
