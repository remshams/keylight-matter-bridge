//! A Key Light that exists only on loopback.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

#[derive(Clone)]
pub struct FakeLight {
    pub name: String,
    pub id: String,
    pub address: SocketAddr,
    inner: Arc<Mutex<Inner>>,
}

struct Inner {
    /// Nobody answers at an address the light has left.
    address: SocketAddr,
    state: Value,
    plugged_in: bool,
    writes: Vec<Value>,
    unanswered: usize,
    blinks: usize,
}

impl FakeLight {
    /// A light that is on, at 40 % and 200 mireds.
    pub fn new(number: u8) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let light = Self {
            name: format!("Test Light {number}"),
            id: format!("02:00:00:00:00:{number:02X}"),
            address,
            inner: Arc::new(Mutex::new(Inner {
                address,
                state: state(1, 40, 200),
                plugged_in: true,
                writes: Vec::new(),
                unanswered: 0,
                blinks: 0,
            })),
        };
        light.serve(listener);
        light
    }

    /// The same light after the router gave it another address.
    pub fn moved(&self) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let moved = Self {
            address: listener.local_addr().unwrap(),
            ..self.clone()
        };
        self.inner.lock().unwrap().address = moved.address;
        moved.serve(listener);
        moved
    }

    fn serve(&self, listener: TcpListener) {
        let inner = self.inner.clone();
        thread::spawn(move || {
            for connection in listener.incoming() {
                let _ = answer(connection.unwrap(), &inner);
            }
        });
    }

    pub fn state(&self) -> Value {
        self.inner.lock().unwrap().state.clone()
    }

    /// Someone uses the Elgato app.
    pub fn set(&self, on: u8, brightness: u8, temperature: u16) {
        self.inner.lock().unwrap().state = state(on, brightness, temperature);
    }

    pub fn plug_in(&self, plugged_in: bool) {
        self.inner.lock().unwrap().plugged_in = plugged_in;
    }

    /// Everything the bridge wrote since the last call.
    pub fn take_writes(&self) -> Vec<Value> {
        std::mem::take(&mut self.inner.lock().unwrap().writes)
    }

    /// How many requests of the bridge got no answer.
    pub fn unanswered(&self) -> usize {
        self.inner.lock().unwrap().unanswered
    }

    pub fn blinks(&self) -> usize {
        self.inner.lock().unwrap().blinks
    }
}

pub fn state(on: u8, brightness: u8, temperature: u16) -> Value {
    json!({"on": on, "brightness": brightness, "temperature": temperature})
}

fn answer(mut connection: TcpStream, inner: &Mutex<Inner>) -> std::io::Result<()> {
    connection.set_read_timeout(Some(Duration::from_secs(1)))?;
    let mut reader = BufReader::new(connection.try_clone()?);
    let mut request = String::new();
    if reader.read_line(&mut request)? == 0 {
        return Ok(());
    }
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header)?;
        let header = header.trim().to_lowercase();
        if header.is_empty() {
            break;
        }
        if let Some(value) = header.strip_prefix("content-length:") {
            length = value.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;

    let mut light = inner.lock().unwrap();
    if !light.plugged_in || light.address != connection.local_addr()? {
        light.unanswered += 1;
        return Ok(());
    }
    match request.split(' ').take(2).collect::<Vec<_>>()[..] {
        ["GET", "/elgato/lights"] => {}
        ["PUT", "/elgato/lights"] => {
            let body: Value = serde_json::from_slice(&body)?;
            let change = body["lights"][0].as_object().unwrap().clone();
            let state = light.state.as_object_mut().unwrap();
            state.extend(change.clone());
            light.writes.push(change.into());
        }
        ["POST", "/elgato/identify"] => light.blinks += 1,
        _ => panic!("the light does not know {request}"),
    }
    let reply = json!({"numberOfLights": 1, "lights": [light.state]}).to_string();
    write!(
        connection,
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
        reply.len()
    )
}
