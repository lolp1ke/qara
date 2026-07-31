// SPDX-License-Identifier: Apache-2.0

use std::sync::Arc;

use dene::global::Global;
use librqbit::Session;

pub struct QaraTorrentSession(pub(crate) Arc<Session>);
impl Global for QaraTorrentSession {}
