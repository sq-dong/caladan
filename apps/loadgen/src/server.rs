use crate::server_stats::ServerStatsAggregator;
use crate::AppConfig;
use arrayvec::ArrayVec;
use shenango::udp::UdpSpawner;
use std::io::{ErrorKind, Write};
use std::net::SocketAddrV4;
use std::slice;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::Connection;
use crate::FakeWorker;
use crate::Payload;
use crate::KBUFSIZE;
use crate::PAYLOAD_SIZE;

use std::io;

fn socket_worker(
    socket: &mut Connection,
    worker: Arc<FakeWorker>,
    stats: Option<Arc<ServerStatsAggregator>>,
) {
    let mut v = vec![0; PAYLOAD_SIZE];
    loop {
        let req = (|| -> io::Result<()> {
            let ingress_tsc = socket.read_exact_with_ingress(&mut v[..PAYLOAD_SIZE])?;
            let mut payload = Payload::deserialize(&mut &v[..PAYLOAD_SIZE])?;
            v.clear();
            worker.work(payload.work_iterations, payload.randomness);
            payload.randomness = shenango::rdtsc();
            payload.serialize_into(&mut v)?;
            socket.write_all(&v[..])?;
            if let Some(ref s) = stats {
                let latency_us = if ingress_tsc != 0 {
                    shenango::tsc_elapsed_us(ingress_tsc)
                } else {
                    0
                };
                s.record(latency_us);
            }
            Ok(())
        })();
        if let Err(e) = req {
            match e.raw_os_error() {
                Some(-104) | Some(104) => break,
                _ => {}
            }
            if e.kind() != ErrorKind::UnexpectedEof {
                println!("Receive thread: {}", e);
            }
            break;
        }
    }
}

fn spawn_stats_reporter(config: &AppConfig, stats: Arc<ServerStatsAggregator>) {
    let backend = config.backend.clone();
    let interval_secs = config.server_stats_interval_secs;
    config.backend.spawn_thread(move || {
        loop {
            backend.sleep(Duration::from_secs(interval_secs));
            stats.print_and_reset();
        }
    });
}

pub fn run_linux_udp_server(config: AppConfig) {
    let worker = config.fakeworker();
    let backend = config.backend;
    let addr = config.addrs[0];

    let stats = config.server_stats.then(ServerStatsAggregator::new);
    if let Some(ref s) = stats {
        spawn_stats_reporter(&config, s.clone());
    }
    let join_handles: Vec<_> = (0..config.nthreads)
        .map(|_| {
            let worker = worker.clone();
            let stats = stats.clone();
            backend.spawn_thread(move || {
                let socket = backend.create_udp_connection(Some(addr), None).unwrap();
                println!("Bound to address {}", socket.local_addr());
                let mut buf = vec![0; KBUFSIZE];
                loop {
                    let (len, remote_addr) = socket.recv_from(&mut buf[..]).unwrap();
                    let recv_done = Instant::now();
                    let payload = Payload::deserialize(&mut &buf[..len]).unwrap();
                    worker.work(payload.work_iterations, payload.randomness);
                    socket.send_to(&buf[..len], remote_addr).unwrap();
                    if let Some(ref s) = stats {
                        s.record(recv_done.elapsed().as_micros() as u64);
                    }
                }
            })
        })
        .collect();

    for j in join_handles {
        j.join().unwrap();
    }
}

pub fn run_tcp_server(config: AppConfig) {
    let backend = config.backend;
    let addr = config.addrs[0];
    let worker = config.fakeworker();

    let stats = config.server_stats.then(ServerStatsAggregator::new);
    if let Some(ref s) = stats {
        spawn_stats_reporter(&config, s.clone());
    }
    let tcpq = backend.create_tcp_listener(addr).unwrap();
    println!("Bound to address {}", addr);
    loop {
        match tcpq.accept() {
            Ok(mut c) => {
                let worker = worker.clone();
                let stats = stats.clone();
                backend.spawn_thread(move || socket_worker(&mut c, worker, stats));
            }
            Err(e) => {
                println!("Listener: {}", e);
            }
        }
    }
}

pub fn run_spawner_server(addr: SocketAddrV4, workerspec: &str) {
    static mut SPAWNER_WORKER: Option<FakeWorker> = None;
    unsafe {
        SPAWNER_WORKER = Some(FakeWorker::create(workerspec).unwrap());
    }
    extern "C" fn echo(d: *mut shenango::ffi::udp_spawn_data) {
        unsafe {
            let buf = slice::from_raw_parts((*d).buf as *mut u8, (*d).len as usize);
            let mut payload = Payload::deserialize(&mut &buf[..]).unwrap();
            #[allow(static_mut_refs)]
            let worker = SPAWNER_WORKER.as_ref().unwrap();
            worker.work(payload.work_iterations, payload.randomness);
            payload.randomness = shenango::rdtsc();
            let mut array = ArrayVec::<_, PAYLOAD_SIZE>::new();
            payload.serialize_into(&mut array).unwrap();
            let _ = UdpSpawner::reply(d, array.as_slice());
            UdpSpawner::release_data(d);
        }
    }

    let _s = unsafe { UdpSpawner::new(addr, echo).unwrap() };

    let wg = shenango::WaitGroup::new();
    wg.add(1);
    wg.wait();
}
