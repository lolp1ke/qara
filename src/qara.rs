// SPDX-License-Identifier: Apache-2.0

use std::env::home_dir;

use dene::{
  app::{App, AppContext, Context},
  element::{
    Component, IntoElement, ParentElement as _, Render, RenderOnce,
    StyleableElement as _,
  },
  elements::{
    Input, InputEvent, InputState, List, ListAdapter, ListState, div,
  },
  entity::Entity,
  focus::Focusable,
  window::Window,
};
use librqbit::{Session, SessionOptions, SessionPersistenceConfig};
use rss::Channel;

use crate::QaraTorrentSession;

#[derive(derive_more::Debug)]
pub struct Qara {
  search: Entity<InputState>,
  search_result: Entity<ListState<SearchListAdapter>>,

  channel: Channel,
}
impl Qara {
  pub fn try_new(cx: &mut Context<Self>) -> anyhow::Result<Self> {
    let downloads_dir = home_dir().expect("no home?").join("qara");
    std::fs::create_dir_all(downloads_dir.clone()).unwrap_or_else(|_| {
      panic!("failed to create dir in {}", downloads_dir.display());
    });
    let this = cx.entity();

    cx.spawn(async move |this, _cx| {
      let global_session = QaraTorrentSession(
        Session::new_with_opts(
          downloads_dir.clone(),
          SessionOptions {
            disable_dht: false,
            persistence: Some(SessionPersistenceConfig::Json {
              folder: Some(downloads_dir),
            }),
            disable_upload: true,
            ..Default::default()
          },
        )
        .await?,
      );

      #[cfg(debug_assertions)]
      {
        let librqbit_api =
          librqbit::Api::new(global_session.0.clone(), None, None);
        let librqbit_interface =
          librqbit::http_api::HttpApi::new(librqbit_api, None);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:3030").await?;
        _cx
          .spawn(async move |_| {
            librqbit_interface
              .make_http_api_and_run(listener, None)
              .await?;
            anyhow::Ok(())
          })
          .detach();
      };

      let cx = _cx.app();
      cx.borrow_mut().set_global(global_session);
      cx.borrow_mut().notify(this.id());
      anyhow::Ok(())
    })
    .detach();

    let search = cx.new_entity(InputState::new);
    cx.on_event(&search, move |search, event: &InputEvent, cx| {
      let InputEvent::Submit(query) = event else {
        return true;
      };

      cx.spawn({
        let this = this.clone();
        let query = query.clone();

        async move |cx| {
          let rss_bytes =
            reqwest::get(format!("https://nyaa.si/?page=rss&q={}", query))
              .await?
              .bytes()
              .await?;
          let channel = Channel::read_from(&*rss_bytes)?;
          cx.update_entity(&this, move |this, cx| {
            tracing::info!("channel: {:?}", channel);
            this.channel = channel;
            this.load_search_items(cx);
          });

          anyhow::Ok(())
        }
      })
      .detach();

      true
    });

    let search_result =
      cx.new_entity(|cx| ListState::new(SearchListAdapter::default(), cx));

    Ok(Self {
      search,
      search_result,
      channel: Channel::default(),
    })
  }

  fn load_search_items(&mut self, cx: &mut App) {
    for item in self.channel.items() {
      self.search_result.update(cx, |search_result, _| {
        if let Some(item) = SearchListItem::from_rss_item(item) {
          search_result.adapter_mut().items.push(item);
        };
      });
    }

    tracing::info!("{:#?}", self.search_result.read(cx).adapter().items);
  }
}
impl Render for Qara {
  fn render(
    &mut self,
    window: &mut Window,
    cx: &mut Context<Self>,
  ) -> impl IntoElement {
    let search = self.search.clone();
    window.handle_input(&search.focus_handle(cx), search);

    div()
      .size_full()
      .flex()
      .flex_col()
      .child(div().w_full().child(Input::new(&self.search)))
      .child(List::new(&self.search_result))
  }
}

#[derive(Debug)]
#[derive(Default)]
struct SearchListAdapter {
  items: Vec<SearchListItem>,
}
impl ListAdapter for SearchListAdapter {
  type Item = SearchListItem;

  fn items_len(&self) -> usize {
    self.items.len()
  }

  fn render_item(
    &mut self,
    idx: usize,
    window: &mut Window,
    cx: &mut Context<ListState<Self>>,
  ) -> Option<Self::Item> {
    self.items.get(idx).cloned()
  }
}

#[derive(Debug)]
#[derive(Clone)]
struct SearchListItem {
  title: String,
  link: String,
  seeders: u16,
  size: String,
}
impl SearchListItem {
  fn from_rss_item(item: &rss::Item) -> Option<Self> {
    let ext = item.extensions().get("nyaa")?;
    let seeders_ext = ext.get("seeders")?.first().cloned().unwrap_or_default();
    let size_ext = ext.get("size")?.first().cloned().unwrap_or_default();

    let title = item.title()?.to_string();
    let link = item.link()?.to_string();
    let seeders = seeders_ext.value()?.parse().ok()?;
    let size = size_ext.value()?.parse().ok()?;
    Some(Self {
      title,
      link,
      seeders,
      size,
    })
  }
}
impl RenderOnce for SearchListItem {
  fn render(
    self,
    window: &mut Window,
    cx: &mut dene::app::App,
  ) -> impl IntoElement {
    div()
      .grid()
      .grid_cols(4)
      .gap_x(1.)
      .child(self.title)
      .child(self.link)
      .child(self.seeders)
      .child(self.size)
  }
}
impl IntoElement for SearchListItem {
  type Element = Component<Self>;

  fn into_element(self) -> Self::Element {
    Component::new(self)
  }
}
