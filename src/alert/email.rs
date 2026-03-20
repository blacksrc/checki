use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Message, SmtpTransport, Transport};

pub fn send_email(
    recipient: &str,
    subject: &str,
    body: &str,
    sender_email: &str,
    sender_password: &str,
) -> Result<(), String> {
    let email = Message::builder()
        .from(
            sender_email
                .parse()
                .map_err(|e| format!("Invalid sender address: {e}"))?,
        )
        .to(recipient
            .parse()
            .map_err(|e| format!("Invalid recipient address: {e}"))?)
        .subject(subject)
        .header(ContentType::TEXT_PLAIN)
        .body(body.to_string())
        .map_err(|e| format!("Failed to build email: {e}"))?;

    let creds = Credentials::new(sender_email.to_string(), sender_password.to_string());

    let mailer = SmtpTransport::starttls_relay("smtp.gmail.com")
        .map_err(|e| format!("SMTP relay error: {e}"))?
        .credentials(creds)
        .build();

    mailer
        .send(&email)
        .map_err(|e| format!("Failed to send email: {e}"))?;

    Ok(())
}
