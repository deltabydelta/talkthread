use talk_core::words::{with_my_words, without_fillers};

#[test]
fn fillers_go_and_the_sentence_stays_whole() {
    for (spoken, written) in [
        ("Um, I need the budget.", "I need the budget."),
        ("I think, uh, we should go.", "I think we should go."),
        ("um the box is er open", "The box is open"),
        ("It is late, um.", "It is late."),
        ("Ummm. Hello.", "Hello."),
        ("Uh.", ""),
        ("The museum is human.", "The museum is human."),
        ("The patient came to the ER.", "The patient came to the ER."),
        ("ER and UM are names.", "ER and UM are names."),
        ("I think, ah, we should ask.", "I think we should ask."),
        ("Line one.\n\nUm, line two.", "Line one.\n\nLine two."),
    ] {
        assert_eq!(without_fillers(spoken, "en"), written);
    }
}

#[test]
fn a_filler_in_english_can_be_a_word_elsewhere() {
    assert_eq!(without_fillers("Er kommt um acht.", "de"), "Er kommt um acht.");
    assert_eq!(without_fillers("Er kommt, äh, um acht.", "de"), "Er kommt um acht.");
    assert_eq!(without_fillers("Tenho um carro.", "pt"), "Tenho um carro.");
}

#[test]
fn my_words_are_written_as_i_write_them() {
    let mine: Vec<String> = ["Windkessel", "OpenFOAM", "Paperthread", "Dr. Nguyen"].map(String::from).into();
    for (heard, written) in [
        ("The wind kessel model", "The Windkessel model"),
        ("The wind castle, again.", "The Windkessel, again."),
        ("I use open foam's solver", "I use OpenFOAM's solver"),
        ("open paper thread.", "open Paperthread."),
        ("ask dr nguyen today", "ask Dr. Nguyen today"),
    ] {
        assert_eq!(with_my_words(heard, &mine), written);
    }
}

#[test]
fn other_words_are_left_alone() {
    let mine: Vec<String> = ["Windkessel", "OpenFOAM", "Anna", "Chen"].map(String::from).into();
    for heard in
        ["The window is open. Foam is soft.", "Opening the windows", "Hannah and Jen came then", "An apple", ""]
    {
        assert_eq!(with_my_words(heard, &mine), heard);
    }
    assert_eq!(with_my_words("nothing to do", &[String::new(), "  ".into()]), "nothing to do");
}
