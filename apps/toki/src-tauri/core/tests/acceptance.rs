//! Runs the Gherkin features in `tests/features`. Every scenario gets its own data file in a
//! temporary folder; the step definitions live in `steps/`, one module per feature.

mod steps;

use cucumber::World as _;

fn main() {
    futures::executor::block_on(steps::W::cucumber().fail_on_skipped().run_and_exit("tests/features"));
}
