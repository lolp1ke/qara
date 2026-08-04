// SPDX-License-Identifier: Apache-2.0

use dene::app::{AppContext as _, Application};
use qara::Qara;

extern crate qara;

fn main() {
  let mut app = Application::new();

  _ = app.run(move |cx| {
    cx.open_window(Default::default(), |window, cx| {
      cx.new_entity(move |cx| Qara::try_new(cx).expect("startup failure"))
    });
  });

  #[cfg(debug_assertions)]
  dbg!(app);
}
