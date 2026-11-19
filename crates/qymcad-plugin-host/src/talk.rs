//! The grants that reach past the document: the network (`net`), being reached from this computer (`net-local`), the
//! journal (`log`) and the words (`words`). The one job owned here: each call of these interfaces is checked against
//! the manifest and the person's decisions before it reaches the program's door, and capped where the package says.
//!
//! `net-local` is linked and its ports checked, but this host opens no listener yet: a listen on a port the manifest
//! lists is refused as failed, with words that say the program does not listen for plugins yet.

use std::time::Instant;

use qymcad_phrase::{Arg, Phrase, key};
use wasmtime::component::Resource;

use crate::bindings::{wit, wit_local, wit_log, wit_net, wit_words};
use crate::state::PluginState;
use crate::{
    AnswerFault, Decision, HostTrap, LogLevel, NetFailure, NetHeader, NetMethod, NetOrigin, NetRequest, PluginLine,
};

/// The longest line of a plugin's journal, in bytes: longer lines are cut at a character boundary. 4096: a line of a
/// stack trace of a guest runtime fits whole.
pub const LINE_BYTES: usize = 4096;

/// The cap of an answer from the network, in bytes: 16 MiB, as the package says.
pub const NET_ANSWER_BYTES: u64 = 16 << 20;

/// The wait for an answer from the network, in seconds, as the package says.
pub const NET_WAIT_SECONDS: u32 = 30;

type Method = crate::bindings::qymcad::plugin::http_types::Method;
type Header = crate::bindings::qymcad::plugin::http_types::Header;

fn method_in(method: Method) -> NetMethod {
    match method {
        Method::Get => NetMethod::Get,
        Method::Head => NetMethod::Head,
        Method::Post => NetMethod::Post,
        Method::Put => NetMethod::Put,
        Method::Patch => NetMethod::Patch,
        Method::Delete => NetMethod::Delete,
    }
}

fn headers_in(headers: Vec<Header>) -> Vec<NetHeader> {
    headers.into_iter().map(|header| NetHeader { name: header.name, value: header.value }).collect()
}

fn headers_out(headers: Vec<NetHeader>) -> Vec<Header> {
    headers.into_iter().map(|header| Header { name: header.name, value: header.value }).collect()
}

impl PluginState {
    fn net_refused(&self, cause: wit_net::NetCause, phrase: &Phrase) -> wit_net::NetRefusal {
        wit_net::NetRefusal { cause, phrase: self.scope().phrase_out(phrase) }
    }

    fn listen_refused(&self, cause: wit_local::ListenCause, phrase: &Phrase) -> wit_local::ListenRefusal {
        wit_local::ListenRefusal { cause, phrase: self.scope().phrase_out(phrase) }
    }
}

impl wit_net::Host for PluginState {
    fn fetch(
        &mut self,
        request: wit_net::HttpRequest,
    ) -> wasmtime::Result<Result<wit_net::HttpResponse, wit_net::NetRefusal>> {
        let Some(origin) = NetOrigin::of_url(&request.url) else {
            let phrase = Phrase::new(key!("plugin-net-bad-url")).with("url", Arg::Text(request.url.clone()));
            return Ok(Err(self.net_refused(wit_net::NetCause::BadUrl(request.url), &phrase)));
        };
        let text = origin.as_str().to_owned();
        if !self.shelf.manifest.origins.contains(&origin) {
            let phrase = Phrase::new(key!("plugin-net-origin-not-asked")).with("origin", Arg::Text(text.clone()));
            return Ok(Err(self.net_refused(wit_net::NetCause::OriginNotAsked(text), &phrase)));
        }
        match self.shelf.granted.origin(&origin) {
            Some(Decision::Allowed) => {}
            Some(Decision::Refused) | None => {
                let phrase = Phrase::new(key!("plugin-net-person-refused")).with("origin", Arg::Text(text.clone()));
                return Ok(Err(self.net_refused(wit_net::NetCause::PersonRefused(text), &phrase)));
            }
        }
        let asked = NetRequest {
            method: method_in(request.method),
            url: request.url,
            headers: headers_in(request.headers),
            body: request.body,
        };
        let began = Instant::now();
        let fetched = self.doors.net.fetch(&asked);
        self.waits.waited(began.elapsed());
        Ok(match fetched {
            Ok(answer) => Ok(wit_net::HttpResponse {
                status: answer.status,
                headers: headers_out(answer.headers),
                body: answer.body,
            }),
            Err(NetFailure::TooBig { bytes }) => {
                let phrase = Phrase::new(key!("plugin-net-too-big"));
                Err(self.net_refused(wit_net::NetCause::TooBig(bytes), &phrase))
            }
            Err(NetFailure::TimedOut { seconds }) => {
                let phrase = Phrase::new(key!("plugin-net-timed-out"));
                Err(self.net_refused(wit_net::NetCause::TimedOut(seconds), &phrase))
            }
            Err(NetFailure::Failed) => {
                let phrase = Phrase::new(key!("plugin-net-failed")).with("origin", Arg::Text(text));
                Err(self.net_refused(wit_net::NetCause::Failed, &phrase))
            }
        })
    }
}

impl wit_local::Host for PluginState {
    fn listen(
        &mut self,
        port: u16,
    ) -> wasmtime::Result<Result<Resource<wit_local::Listener>, wit_local::ListenRefusal>> {
        let count = Arg::count(port);
        if !self.shelf.manifest.ports.contains(&port) {
            let phrase = Phrase::new(key!("plugin-listen-port-not-asked")).with("port", count);
            return Ok(Err(self.listen_refused(wit_local::ListenCause::PortNotAsked(port), &phrase)));
        }
        let phrase = Phrase::new(key!("plugin-listen-not-carried")).with("port", count);
        Ok(Err(self.listen_refused(wit_local::ListenCause::Failed, &phrase)))
    }
}

/// A handle of the listen grant: the host never hands one out, so a plugin holding one made it up.
fn no_listener<T>() -> wasmtime::Result<T> {
    Err(wasmtime::Error::new(HostTrap { what: AnswerFault::Handle }))
}

impl wit_local::HostListener for PluginState {
    fn port(&mut self, _listener: Resource<wit_local::Listener>) -> wasmtime::Result<u16> {
        no_listener()
    }

    fn next(
        &mut self,
        _listener: Resource<wit_local::Listener>,
    ) -> wasmtime::Result<Option<Resource<wit_local::Exchange>>> {
        no_listener()
    }

    fn drop(&mut self, _listener: Resource<wit_local::Listener>) -> wasmtime::Result<()> {
        no_listener()
    }
}

impl wit_local::HostExchange for PluginState {
    fn request(&mut self, _exchange: Resource<wit_local::Exchange>) -> wasmtime::Result<wit_local::LocalRequest> {
        no_listener()
    }

    fn respond(
        &mut self,
        _exchange: Resource<wit_local::Exchange>,
        _response: wit_local::LocalResponse,
    ) -> wasmtime::Result<()> {
        no_listener()
    }

    fn drop(&mut self, _exchange: Resource<wit_local::Exchange>) -> wasmtime::Result<()> {
        no_listener()
    }
}

/// `text` cut to at most [`LINE_BYTES`], at a character boundary.
pub(crate) fn cut(mut text: String) -> String {
    if text.len() > LINE_BYTES {
        let mut end = LINE_BYTES;
        while !text.is_char_boundary(end) {
            end = end.saturating_sub(1);
        }
        text.truncate(end);
    }
    text
}

impl wit_log::Host for PluginState {
    fn write(&mut self, level: wit_log::Level, text: String) -> wasmtime::Result<()> {
        let Some(dropped_before) = self.journal.admit() else { return Ok(()) };
        let line = PluginLine {
            plugin: self.plugin().clone(),
            level: match level {
                wit_log::Level::Trace => LogLevel::Trace,
                wit_log::Level::Debug => LogLevel::Debug,
                wit_log::Level::Info => LogLevel::Info,
                wit_log::Level::Warn => LogLevel::Warn,
                wit_log::Level::Error => LogLevel::Error,
            },
            text: cut(text),
            dropped_before,
        };
        self.doors.journal.write(line);
        Ok(())
    }
}

impl wit_words::Host for PluginState {
    fn language(&mut self) -> wasmtime::Result<String> {
        Ok(self.doors.words.language().as_str().to_owned())
    }

    fn say(&mut self, phrase: wit::Phrase) -> wasmtime::Result<String> {
        let phrase = self.scope().phrase(&phrase).ok_or(HostTrap { what: AnswerFault::Phrase })?;
        Ok(self.doors.words.say(&phrase))
    }

    fn has(&mut self, key: wit::MessageKey) -> wasmtime::Result<wit_words::Presence> {
        let present = self.scope().key(&key).is_some_and(|key| self.doors.words.has(&key));
        Ok(if present { wit_words::Presence::Present } else { wit_words::Presence::Absent })
    }
}
