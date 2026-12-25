// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.

use crate::messages::{self as m, kind};
use crate::socket::{self, Ear, Line};
use crate::{library, Code, Error, Game, Result, Session};
use flate2::read::GzDecoder;
use prost::Message;
use rand_core::RngCore;
use std::collections::VecDeque;
use std::io::Read;
use std::time::Duration;

const PROTOCOL: u32 = 65_581;
const PACKAGE_VERSION: u32 = 1_771;
const SYSTEM: u32 = 20;
const IS_PROTOBUF: u32 = 1 << 31;
const SOMEONE: u64 = 0x0110_0001_0000_0000;
const ANONYMOUS: u64 = 0x01A0_0000_0000_0000;
const LARGEST: u64 = 256 << 20;
const HEARTBEAT: Duration = Duration::from_secs(9);
const MOST_OTHERS: usize = 10_000;

#[derive(Debug, Clone)]
pub(crate) struct Packet {
    pub kind: u32,
    pub header: m::Header,
    pub body: Vec<u8>,
}

impl Packet {
    fn read(bytes: &[u8]) -> Option<Self> {
        let kind = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?);
        if kind & IS_PROTOBUF == 0 {
            return None;
        }
        let length = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?) as usize;
        let end = 8usize.checked_add(length)?;
        Some(Self {
            kind: kind & !IS_PROTOBUF,
            header: m::Header::decode(bytes.get(8..end)?).ok()?,
            body: bytes[end..].to_vec(),
        })
    }

    fn write(kind: u32, header: &m::Header, body: &[u8]) -> Vec<u8> {
        let mut bytes = (kind | IS_PROTOBUF).to_le_bytes().to_vec();
        bytes.extend((header.encoded_len() as u32).to_le_bytes());
        bytes.extend(header.encode_to_vec());
        bytes.extend(body);
        bytes
    }

    pub fn decode<M: Message + Default>(&self) -> Result<M> {
        Ok(M::decode(&*self.body)?)
    }
}

fn unpack(body: &[u8], packets: &mut VecDeque<Packet>) -> Result<()> {
    let multi = m::Multi::decode(body)?;
    let mut content = multi.body.unwrap_or_default();
    if multi.unzipped_size.unwrap_or(0) > 0 {
        let mut unzipped = Vec::new();
        let mut reader = GzDecoder::new(&*content).take(LARGEST);
        (reader.read_to_end(&mut unzipped))
            .map_err(|error| Error::Unexpected(format!("messages: {error}")))?;
        content = unzipped;
    }
    let mut rest = &content[..];
    while let Some((length, after)) = rest.split_first_chunk::<4>() {
        let length = u32::from_le_bytes(*length) as usize;
        let Some((packet, after)) = after.split_at_checked(length) else {
            return Err(Error::Unexpected("messages cut short".into()));
        };
        packets.extend(Packet::read(packet));
        rest = after;
    }
    Ok(())
}

pub struct Client {
    line: Box<dyn Line>,
    received: VecDeque<Packet>,
    steam_id: u64,
    session: i32,
    jobs: u64,
    cell: u32,
    country: String,
    heartbeat: Duration,
}

impl Client {
    pub fn connect() -> Result<Self> {
        Self::over(socket::connect()?)
    }

    pub(crate) fn over(line: Box<dyn Line>) -> Result<Self> {
        let mut client = Self {
            line,
            received: VecDeque::new(),
            steam_id: 0,
            session: 0,
            jobs: 0,
            cell: 0,
            country: String::new(),
            heartbeat: HEARTBEAT,
        };
        let hello = m::Hello {
            protocol: Some(PROTOCOL),
        };
        client.send(kind::HELLO, m::Header::default(), &hello)?;
        Ok(client)
    }

    pub fn sign_in_as_nobody(&mut self) -> Result<()> {
        self.steam_id = ANONYMOUS;
        self.log_on(m::LogOn::default())
    }

    pub fn sign_in(&mut self, session: &Session, machine: &str) -> Result<()> {
        self.steam_id = SOMEONE;
        let number = rand_core::OsRng.next_u32();
        self.log_on(m::LogOn {
            account: Some(session.account.clone()),
            token: Some(session.token.clone()),
            remember: Some(true),
            machine: Some(machine.to_owned()),
            login_id: Some(m::Address { v4: Some(number) }),
            ..Default::default()
        })
    }

    fn log_on(&mut self, message: m::LogOn) -> Result<()> {
        let message = m::LogOn {
            protocol: Some(PROTOCOL),
            package_version: Some(PACKAGE_VERSION),
            system: Some(SYSTEM),
            language: Some("english".into()),
            cell: Some(0),
            knows_rate_limits: Some(true),
            ..message
        };
        let header = self.header();
        self.send(kind::LOG_ON, header, &message)?;
        let packet = self.wait(|packet| packet.kind == kind::LOG_ON_ANSWER)?;
        let answer: m::LogOnAnswer = packet.decode()?;
        Code::check(answer.result, "log on")?;
        self.steam_id = packet.header.steam_id.unwrap_or(self.steam_id);
        self.session = packet.header.session.unwrap_or(0);
        self.cell = answer.cell.unwrap_or(0);
        self.country = answer.country.unwrap_or_default();
        let heartbeat = answer.heartbeat.and_then(|seconds| seconds.try_into().ok());
        if let Some(seconds @ 1..) = heartbeat {
            self.heartbeat = Duration::from_secs(seconds);
        }
        Ok(())
    }

    pub fn game(&mut self, id: u32) -> Result<Option<Game>> {
        library::one(self, id)
    }

    pub fn steam_id(&self) -> u64 {
        self.steam_id
    }

    pub(crate) fn country(&self) -> &str {
        &self.country
    }

    pub(crate) fn heartbeat(&self) -> Duration {
        self.heartbeat
    }

    pub(crate) fn beat(&mut self) -> Result<()> {
        let header = self.header();
        self.send(kind::HEARTBEAT, header, &m::Empty {})
    }

    pub(crate) fn ear(&self) -> Result<Box<dyn Ear>> {
        self.line.ear()
    }

    pub(crate) fn post(&mut self, kind: u32, method: Option<String>, body: &[u8]) -> Result<u64> {
        self.jobs += 1;
        let header = m::Header {
            job: Some(self.jobs),
            method,
            ..self.header()
        };
        self.line.send(Packet::write(kind, &header, body))?;
        Ok(self.jobs)
    }

    pub(crate) fn take(&mut self) -> Result<VecDeque<Packet>> {
        while let Some(message) = self.line.take()? {
            self.keep(&message)?;
        }
        Ok(std::mem::take(&mut self.received))
    }

    pub(crate) fn leave(&mut self) {
        if std::mem::take(&mut self.session) != 0 {
            let header = self.header();
            let _ = self.send(kind::LOG_OFF, header, &m::Empty {});
        }
        self.line.close();
    }

    fn keep(&mut self, message: &[u8]) -> Result<()> {
        match Packet::read(message) {
            Some(packet) if packet.kind == kind::MULTI => unpack(&packet.body, &mut self.received),
            packet => {
                self.received.extend(packet);
                Ok(())
            }
        }
    }

    pub(crate) fn cell(&self) -> u32 {
        self.cell
    }

    fn header(&self) -> m::Header {
        m::Header {
            steam_id: Some(self.steam_id),
            session: Some(self.session),
            ..Default::default()
        }
    }

    fn send(&mut self, kind: u32, header: m::Header, body: &impl Message) -> Result<()> {
        self.line
            .send(Packet::write(kind, &header, &body.encode_to_vec()))
    }

    pub(crate) fn wait(&mut self, suits: impl Fn(&Packet) -> bool) -> Result<Packet> {
        if let Some(at) = self.received.iter().position(&suits) {
            return Ok(self.received.remove(at).expect("just found"));
        }
        let mut looked_at = self.received.len();
        loop {
            let message = self.line.receive()?;
            self.keep(&message)?;
            while looked_at < self.received.len() {
                if suits(&self.received[looked_at]) {
                    return Ok(self.received.remove(looked_at).expect("in range"));
                }
                if self.received[looked_at].kind == kind::LOGGED_OFF {
                    let reason: m::LoggedOff = self.received[looked_at].decode()?;
                    return Err(Error::Steam(Code(reason.result.unwrap_or(2)), "logged off"));
                }
                looked_at += 1;
            }
            if looked_at > MOST_OTHERS {
                return Err(Error::Unexpected("no answer".into()));
            }
        }
    }

    pub(crate) fn ask(&mut self, kind: u32, body: &impl Message) -> Result<u64> {
        self.jobs += 1;
        let header = m::Header {
            job: Some(self.jobs),
            ..self.header()
        };
        self.send(kind, header, body)?;
        Ok(self.jobs)
    }

    pub(crate) fn answer(&mut self, kind: u32, job: u64) -> Result<Packet> {
        self.wait(|packet| packet.kind == kind && packet.header.answered_job == Some(job))
    }

    pub(crate) fn call<A: Message + Default>(
        &mut self,
        method: &'static str,
        question: &impl Message,
    ) -> Result<A> {
        self.jobs += 1;
        let job = self.jobs;
        let is_signed_in = self.session != 0;
        let header = m::Header {
            job: Some(job),
            method: Some(method.into()),
            ..if is_signed_in {
                self.header()
            } else {
                m::Header::default()
            }
        };
        let kind = if is_signed_in {
            kind::SERVICE_CALL
        } else {
            kind::SERVICE_CALL_SIGNED_OUT
        };
        self.send(kind, header, question)?;
        let packet = self.answer(kind::SERVICE_ANSWER, job)?;
        Code::check(packet.header.result, method)?;
        packet.decode()
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        self.leave();
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use flate2::write::GzEncoder;
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    pub type Script = Box<dyn FnMut(&Packet) -> Vec<Vec<u8>> + Send>;

    pub struct FakeLine {
        pub script: Script,
        pub answers: VecDeque<Vec<u8>>,
        pub asked: Arc<Mutex<Vec<Packet>>>,
    }

    impl Line for FakeLine {
        fn send(&mut self, message: Vec<u8>) -> Result<()> {
            let packet = Packet::read(&message).unwrap();
            self.answers.extend((self.script)(&packet));
            self.asked.lock().unwrap().push(packet);
            Ok(())
        }

        fn receive(&mut self) -> Result<Vec<u8>> {
            let answer = self.answers.pop_front();
            answer.ok_or_else(|| Error::Network("silent".into()))
        }

        fn take(&mut self) -> Result<Option<Vec<u8>>> {
            match self.answers.pop_front() {
                Some(message) if message.is_empty() => Err(Error::Network("lost".into())),
                message => Ok(message),
            }
        }

        fn ear(&self) -> Result<Box<dyn Ear>> {
            Ok(Box::new(FakeEar))
        }

        fn close(&mut self) {}
    }

    struct FakeEar;

    impl Ear for FakeEar {
        fn wait(&self, _: Duration) -> Result<()> {
            std::thread::sleep(Duration::from_millis(1));
            Ok(())
        }
    }

    pub fn client(script: Script) -> (Client, Arc<Mutex<Vec<Packet>>>) {
        let asked = Arc::default();
        let line = FakeLine {
            script,
            answers: VecDeque::new(),
            asked: Arc::clone(&asked),
        };
        (Client::over(Box::new(line)).unwrap(), asked)
    }

    pub fn reply(question: &Packet, kind: u32, body: &impl Message) -> Vec<u8> {
        let header = m::Header {
            answered_job: question.header.job,
            result: Some(1),
            steam_id: Some(SOMEONE | 42),
            session: Some(7),
            ..Default::default()
        };
        Packet::write(kind, &header, &body.encode_to_vec())
    }

    fn multi(messages: &[Vec<u8>], is_zipped: bool) -> Vec<u8> {
        let mut content = Vec::new();
        for message in messages {
            content.extend((message.len() as u32).to_le_bytes());
            content.extend(message);
        }
        let size = content.len() as u32;
        if is_zipped {
            let mut encoder = GzEncoder::new(Vec::new(), Default::default());
            encoder.write_all(&content).unwrap();
            content = encoder.finish().unwrap();
        }
        let body = m::Multi {
            unzipped_size: is_zipped.then_some(size),
            body: Some(content),
        };
        Packet::write(kind::MULTI, &m::Header::default(), &body.encode_to_vec())
    }

    pub fn session() -> Session {
        Session {
            account: "otter".into(),
            token: "secret".into(),
        }
    }

    pub fn logged_on(question: &Packet) -> Vec<u8> {
        let answer = m::LogOnAnswer {
            result: Some(1),
            cell: Some(4),
            ..Default::default()
        };
        reply(question, kind::LOG_ON_ANSWER, &answer)
    }

    #[test]
    fn answers_are_found_among_other_messages() {
        for is_zipped in [false, true] {
            let script = move |question: &Packet| match question.kind {
                kind::LOG_ON => {
                    let licenses = m::Licenses {
                        result: Some(1),
                        licenses: vec![m::License::default()],
                    };
                    let licenses = reply(question, kind::LICENSES, &licenses);
                    vec![multi(
                        &[licenses.clone(), logged_on(question), licenses],
                        is_zipped,
                    )]
                }
                kind::SERVICE_CALL => {
                    let other = Packet {
                        header: m::Header {
                            job: Some(99),
                            ..Default::default()
                        },
                        ..question.clone()
                    };
                    let answer = |code| m::ManifestCodeAnswer { code: Some(code) };
                    vec![
                        reply(&other, kind::SERVICE_ANSWER, &answer(1)),
                        reply(question, kind::SERVICE_ANSWER, &answer(2)),
                    ]
                }
                _ => Vec::new(),
            };
            let (mut client, asked) = client(Box::new(script));
            client.sign_in(&session(), "phone").unwrap();
            assert_eq!(client.steam_id() & 0xFFFF_FFFF, 42);
            assert_eq!(client.cell(), 4);
            for _ in 0..2 {
                let packet = client.wait(|packet| packet.kind == kind::LICENSES);
                let licenses: m::Licenses = packet.unwrap().decode().unwrap();
                assert_eq!(licenses.licenses.len(), 1);
            }
            let answer: m::ManifestCodeAnswer = (client.call("Any.Thing#1", &m::Empty {})).unwrap();
            assert_eq!(answer.code, Some(2));
            drop(client);
            let asked = asked.lock().unwrap();
            let kinds: Vec<u32> = asked.iter().map(|packet| packet.kind).collect();
            let expected = [kind::HELLO, kind::LOG_ON, kind::SERVICE_CALL, kind::LOG_OFF];
            assert_eq!(kinds, expected);
            assert_eq!(asked[2].header.session, Some(7));
        }
    }

    #[test]
    fn a_refusal_says_why() {
        let script = |question: &Packet| {
            let answer = m::LogOnAnswer {
                result: Some(84),
                ..Default::default()
            };
            vec![reply(question, kind::LOG_ON_ANSWER, &answer)]
        };
        let (mut client, _) = client(Box::new(script));
        let error = client.sign_in(&session(), "phone").unwrap_err();
        assert_eq!(error.name(), "too-many-tries");
        assert!(!format!("{error} {error:?}").contains("secret"));
    }

    #[test]
    fn damaged_messages_are_ignored() {
        assert!(Packet::read(&[]).is_none());
        assert!(Packet::read(&[1, 0, 0, 0x80, 255, 255, 255, 255]).is_none());
        assert!(Packet::read(&[1, 0, 0, 0, 0, 0, 0, 0]).is_none());
        let mut packets = VecDeque::new();
        let cut = m::Multi {
            unzipped_size: None,
            body: Some(vec![9, 0, 0, 0, 1]),
        };
        assert!(unpack(&cut.encode_to_vec(), &mut packets).is_err());
    }
}
