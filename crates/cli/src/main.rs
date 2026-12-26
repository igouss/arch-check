use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let out = arch_check::run_args(env::args().skip(1));
    if !out.stdout.is_empty() {
        print!("{}", out.stdout);
    }
    if !out.stderr.is_empty() {
        eprint!("{}", out.stderr);
    }
    if out.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
