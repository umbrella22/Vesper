// Native event loops require the process main thread. Run the real entry point
// with the windowed integration driver in place of the command-line argument parser.
#![allow(dead_code, unused_imports)]
include!("main.rs");
