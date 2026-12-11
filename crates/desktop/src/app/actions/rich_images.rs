//! Files given to an editor (pasted, dropped or chosen): they are attached to the open issue,
//! and the pictures among them go into the text where the caret is.
//! Owns: `Tracklet::editor_files`. Entry points: `desc_rich`, `comment_rich`.
//! Not allowed: rendering.
use crate::app::Tracklet;
use crate::i18n;
use gpui::Context;
use ui::input::RichEvent;
use uuid::Uuid;

impl Tracklet {
    pub(in crate::app) fn editor_files(
        &mut self,
        comment: bool,
        event: &RichEvent,
        cx: &mut Context<Self>,
    ) {
        let Some(issue) = self.detail.as_ref().map(|d| d.id) else {
            return;
        };
        match event {
            RichEvent::PasteImage { bytes, format } => {
                let picture = self.attach_pasted_image(issue, bytes.clone(), format, cx);
                self.place_pictures(issue, comment, picture.into_iter().collect(), cx);
            }
            RichEvent::DropFiles(paths) => {
                let pictures = self.attach_paths(issue, paths.clone(), cx);
                self.place_pictures(issue, comment, pictures, cx);
            }
            RichEvent::PickImage => {
                let chosen = cx.prompt_for_paths(gpui::PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: true,
                    prompt: Some(i18n::t(i18n::MAC_APP_INSERT).into()),
                });
                cx.spawn(async move |this, cx| {
                    if let Ok(Ok(Some(paths))) = chosen.await {
                        let _ = this.update(cx, |t, cx| {
                            let pictures = t.attach_paths(issue, paths, cx);
                            t.place_pictures(issue, comment, pictures, cx);
                        });
                    }
                })
                .detach();
            }
            _ => {}
        }
    }

    /// Put `pictures` into the description or the comment being written, if `issue` is still
    /// the one open.
    pub(crate) fn place_pictures(
        &mut self,
        issue: Uuid,
        comment: bool,
        pictures: Vec<(Uuid, String)>,
        cx: &mut Context<Self>,
    ) {
        let Some(d) = self.detail.as_ref().filter(|d| d.id == issue) else {
            return;
        };
        let editor = if comment {
            d.comment.clone()
        } else {
            d.desc.clone()
        };
        // Each goes in after the one before it.
        for (id, name) in pictures {
            editor.update(cx, |input, cx| input.insert_image(id, &name, cx));
        }
    }
}
