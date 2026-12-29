use talk_core::guard::{problem, tidy};

#[test]
fn a_faithful_text_passes() {
    for (spoken, written) in [
        (
            "I need the the budget numbers for 2027 before Wednesday",
            "Hello,\n\nI need the budget numbers for 2027 before Wednesday.\n\nBest regards",
        ),
        ("the cost of 12000 dollars is too high", "The cost of $12,000 is too high."),
        ("page 8 has 3 mistakes", "Page eight has three mistakes."),
        (
            "I would be really really grateful if somebody could tell me where I can find the key for room 21",
            "Where is the key for room 21?",
        ),
        ("I should not lift anything heavy for 5 days", "Avoid lifting anything heavy for five days."),
        ("nobody has come to repair the printer", "No one has come to repair the printer."),
        ("one of the boxes was damaged", "A box was damaged."),
        ("we should move the meeting to Thursday at 3 30", "We should move the meeting to Thursday at 3:30."),
        ("the trains are not running so the meeting on Friday is cancelled", "The meeting on Friday is cancelled."),
        (
            "the printer on floor 3 is broken and nobody has come to repair it and we really need it",
            "The printer on floor 3 is broken, and we really need it.",
        ),
        ("I will send the plan", "Hello,\n\nI will send the plan. Please do not hesitate to call.\n\nBest regards"),
        (
            "ask if the copy of the 5th chapter is ready",
            "Dear colleague,\n\nIs the copy of the fifth chapter ready?\n\nKind regards",
        ),
        (
            "the parcel went to the wrong address",
            "Dear Sir or Madam,\n\nI am writing to inform you that the parcel was delivered to the wrong address.\n\nSincerely",
        ),
    ] {
        assert_eq!(problem(spoken, written), None, "{written}");
    }
}

#[test]
fn a_changed_fact_is_found() {
    for (spoken, written) in [
        ("tell me where I can find the key for room 21", "I will not be there at 9 because the bus from Rome is late."),
        ("where is the key for the garden", "I will be there because the bus from Rome is late."),
        ("the dose is 2.5 milligrams twice a day not three times", "The dose is 2.5 milligrams twice a day."),
        ("the dose is 2.5 milligrams", "The dose is 25 milligrams."),
        ("I can not come on Monday", "I can come on Monday."),
        ("there is no fever and no cough", "There is fever and cough."),
        ("the trains don't run on Sunday", "The trains run on Sunday."),
        ("call me at 3 30", "Call me at 3."),
        ("she has no fever and does not take the pills", "She has no fever and takes the pills."),
        ("I can come on Monday", "I cannot come on Monday."),
        ("call me at 4", "Call me at 4 or 5."),
        ("call me", ""),
        ("the plan is fine", "The plan is fine. [signature]"),
    ] {
        assert!(problem(spoken, written).is_some(), "{written}");
    }
}

#[test]
fn placeholders_are_taken_out() {
    assert_eq!(
        tidy("Dear [Name],\n\nThe plan is fine.\n\nBest regards,\n[Your Name]"),
        "Hello,\n\nThe plan is fine.\n\nBest regards"
    );
    assert_eq!(tidy("Hi Ravi,\n\nDone.\n\nBest regards,\n[Your Name]"), "Hi Ravi,\n\nDone.\n\nBest regards");
    assert_eq!(tidy("  The list [see above] stays.  "), "The list [see above] stays.");
}
