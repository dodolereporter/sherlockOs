//! « Demander à Sherlock » in the header of every page (lot A-32): the button asks the
//! launcher's service for his panel, « Aide-moi avec : <page> » written in it.
//! Captures: those of every page, which show the button.

use std::io::{BufRead as _, BufReader, Write as _};

use super::*;

#[test]
fn every_page_asks_sherlock_for_help_with_itself() {
    let (tmp, mut app) = bench_with("ask-sherlock", &[]);
    let socket = tmp.0.join("launcher.sock");
    let listener = std::os::unix::net::UnixListener::bind(&socket).expect("socket");
    app.sherlock_socket = Some(socket);
    for page in [Page::Network, Page::Sound, Page::Sherlock] {
        let _ = app.update(Message::Go(page));
        app.settle();
        let messages: Vec<Message> = {
            let mut ui = simulator(&app, SIZES[0].0);
            ui.click(t::ASK_SHERLOCK.get()).expect("the button");
            ui.into_messages().collect()
        };
        assert!(
            messages
                .iter()
                .any(|m| matches!(m, Message::AskSherlock(asked) if *asked == page)),
            "{page:?}: {messages:?}"
        );
        let server = {
            let listener = listener.try_clone().expect("listener");
            std::thread::spawn(move || {
                let (stream, _) = listener.accept().expect("a client");
                let mut line = String::new();
                BufReader::new(&stream)
                    .read_line(&mut line)
                    .expect("a line");
                (&stream).write_all(b"ok\n").expect("reply");
                line
            })
        };
        let _ = app.update(Message::AskSherlock(page));
        assert_eq!(
            server.join().expect("server"),
            format!("ask Aide-moi avec : {}\n", page.name())
        );
    }
}
