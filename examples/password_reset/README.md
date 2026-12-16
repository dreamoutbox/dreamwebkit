# password_reset

Runs the full forgot-password and reset-password flow against PostgreSQL using `MockEmailSender` by default, or `SmtpEmailSender` when `SMTP_HOST` is set.

## Environment
- `DATABASE_URL` (default: `postgres://dream:dream@localhost:5432/dream`)
- `SMTP_HOST` (optional; enables `SmtpEmailSender`)
- `SMTP_PORT` (default: `1025`)
- `SMTP_FROM` (default: `no-reply@example.com`)

## Run
```sh
./scripts/compose-up.sh
cargo run --example password_reset --features "user,smtp"
```
