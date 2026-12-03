use app::mail::PasswordChanged;
use laravel::http::client;
use laravel::mail;
use laravel::testing::prelude::*;

#[laravel::test]
async fn sweego_receives_the_rendered_mail(_app: Application) -> laravel::Result<()> {
    let http = client::fake().prevent_stray_requests().with("api.sweego.io/send", 200);

    mail::mailer("sweego")
        .to("taylor@example.com")
        .send(PasswordChanged)
        .await?;

    http.assert_sent(|request| {
        let body = request.data();
        body["recipients"][0]["email"] == "taylor@example.com"
            && body["subject"] == "Dein Passwort wurde geändert"
            && body["campaign-type"] == "transac"
            && body["message-html"]
                .as_str()
                .is_some_and(|html| html.contains("Passwort geändert"))
            && body["message-txt"]
                .as_str()
                .is_some_and(|text| text.contains("Passwort geändert"))
    });

    Ok(())
}

#[laravel::test]
async fn a_refusal_by_sweego_fails_the_delivery(_app: Application) {
    let _http = client::fake().prevent_stray_requests().with("api.sweego.io/send", 422);

    let delivery = mail::mailer("sweego")
        .to("taylor@example.com")
        .send(PasswordChanged)
        .await;

    assert!(delivery.is_err());
}
