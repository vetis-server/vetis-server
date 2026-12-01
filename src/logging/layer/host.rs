use dashmap::DashMap;
use std::fmt::Write as FmtWrite;
use std::io::Write;
use tracing::{Event, Subscriber, span};
use tracing_appender::{
    non_blocking::{NonBlocking, WorkerGuard},
    rolling::{RollingFileAppender, Rotation},
};
use tracing_subscriber::{Layer, layer::Context, registry::LookupSpan};

// Estrutura armazenada dentro das extensions de cada Span
struct HostTag(String);

// Visitor para extrair o campo "host" do span
struct HostVisitor {
    host: Option<String>,
}

impl tracing::field::Visit for HostVisitor {
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        if field.name() == "host" {
            self.host = Some(value.to_string());
        }
    }

    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        if field.name() == "host" {
            self.host = Some(
                format!("{:?}", value)
                    .trim_matches('"')
                    .to_string(),
            );
        }
    }
}

// Layer customizada que mantém um writer por hostname
pub struct HostRoutingLayer {
    log_dir: String,
    writers: DashMap<String, (NonBlocking, WorkerGuard)>,
}

impl HostRoutingLayer {
    pub fn new(log_dir: impl Into<String>) -> Self {
        Self { log_dir: log_dir.into(), writers: DashMap::new() }
    }

    fn write_to_host(&self, host: &str, line: &[u8]) {
        // Sanitiza o hostname para evitar path traversal (ex: "../")
        let safe_host: String = host
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
            .collect();

        let entry = self
            .writers
            .entry(safe_host.clone())
            .or_insert_with(|| {
                let appender = RollingFileAppender::new(
                    Rotation::DAILY,
                    &self.log_dir,
                    format!("{}.log", safe_host),
                );
                tracing_appender::non_blocking(appender)
            });

        let mut writer = entry
            .value()
            .0
            .clone();
        let _ = writer.write_all(line);
    }
}

impl<S> Layer<S> for HostRoutingLayer
where
    S: Subscriber + for<'a> LookupSpan<'a>,
{
    fn on_new_span(&self, attrs: &span::Attributes<'_>, id: &span::Id, ctx: Context<'_, S>) {
        let mut visitor = HostVisitor { host: None };
        attrs.record(&mut visitor);

        if let Some(host) = visitor.host {
            if let Some(span) = ctx.span(id) {
                span.extensions_mut()
                    .insert(HostTag(host));
            }
        }
    }

    fn on_event(&self, event: &Event<'_>, ctx: Context<'_, S>) {
        // Sobe a árvore de spans da requisição atual procurando o HostTag
        let host = ctx
            .event_scope(event)
            .and_then(|scope| {
                scope
                    .from_root()
                    .find_map(|span| {
                        span.extensions()
                            .get::<HostTag>()
                            .map(|tag| tag.0.clone())
                    })
            });

        let target_host = host
            .as_deref()
            .unwrap_or("system");

        // Formata a linha de log (aqui em formato simples; pode ser serializado em JSON)
        let mut msg = String::new();
        let meta = event.metadata();
        let _ = write!(&mut msg, "[{}] {}: ", meta.level(), meta.target());

        let mut msg_visitor = MessageVisitor(&mut msg);
        event.record(&mut msg_visitor);
        msg.push('\n');

        self.write_to_host(target_host, msg.as_bytes());
    }
}

struct MessageVisitor<'a>(&'a mut String);

impl<'a> tracing::field::Visit for MessageVisitor<'a> {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        let _ = write!(self.0, "{}={:?} ", field.name(), value);
    }
}
