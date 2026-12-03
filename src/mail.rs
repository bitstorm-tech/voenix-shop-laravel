use laravel::mail::Mailable;

#[derive(Mailable)]
#[mail(subject = "Bitte bestätige deine E-Mail-Adresse")]
pub struct AccountConfirmation {
    pub url: String,
}

#[derive(Mailable)]
#[mail(subject = "Setze dein Passwort zurück")]
pub struct PasswordReset {
    pub url: String,
}

/// Its link opens the reset form as well, but nobody asked for this mail, so the copy invites.
#[derive(Mailable)]
#[mail(subject = "Dein Zugang zum Voenix Lieferantenportal")]
pub struct SupplierInvitation {
    pub url: String,
}

/// Goes to the new address, which only becomes the account's address once the link is opened.
#[derive(Mailable)]
#[mail(subject = "Bitte bestätige deine neue E-Mail-Adresse")]
pub struct EmailChangeConfirmation {
    pub new_email: String,
    pub url: String,
}

/// Warns the old address that it is about to be replaced.
#[derive(Mailable)]
#[mail(subject = "Änderung deiner E-Mail-Adresse angefordert")]
pub struct EmailChangeNotice {
    pub new_email: String,
}

#[derive(Mailable)]
#[mail(subject = "Dein Passwort wurde geändert")]
pub struct PasswordChanged;
