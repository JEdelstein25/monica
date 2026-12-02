//! PHP's `App\Helpers\FormHelper`.

/// `FormHelper::getNameOrderForForms`: which name the contact forms ask for first for a user
/// whose `name_order` is this, `lastname` or `firstname`.
pub fn name_order_for_forms(name_order: &str) -> &'static str {
    match name_order {
        "lastname_firstname"
        | "lastname_firstname_nickname"
        | "lastname_nickname_firstname"
        | "nickname_lastname_firstname" => "lastname",
        _ => "firstname",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// tests/Unit/Helpers/FormHelperTest.php, plus the orders it leaves out.
    #[test]
    fn name_order_for_forms_matches_php() {
        for (order, expected) in [
            ("firstname_lastname", "firstname"),
            ("firstname_lastname_nickname", "firstname"),
            ("firstname_nickname_lastname", "firstname"),
            ("nickname", "firstname"),
            ("nickname_firstname_lastname", "firstname"),
            ("", "firstname"),
            ("lastname_firstname", "lastname"),
            ("lastname_firstname_nickname", "lastname"),
            ("lastname_nickname_firstname", "lastname"),
            ("nickname_lastname_firstname", "lastname"),
            ("Lastname_firstname", "firstname"),
        ] {
            assert_eq!(name_order_for_forms(order), expected, "{order:?}");
        }
    }
}
