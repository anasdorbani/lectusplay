//! The threads that answer the app. Most only wait for somebody on the network: with as many as the computer has cores, as the generator has it, a few places that do not answer would hold up everything else.
//! A file only for the app: a browser asks Home, which has threads of its own.

use flutter_rust_bridge::DefaultHandler;
use flutter_rust_bridge::for_generated::{SimpleThreadPool, lazy_static};

const THREADS: usize = 24;

lazy_static! {
    pub static ref FLUTTER_RUST_BRIDGE_HANDLER: DefaultHandler<SimpleThreadPool> =
        DefaultHandler::new_simple(SimpleThreadPool(
            threadpool::Builder::new()
                .num_threads(THREADS)
                .thread_name("app".into())
                .build()
        ));
}
