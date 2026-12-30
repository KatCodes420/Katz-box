# Katz-box Backup Notes

## Current development setup
- Encrypted PostgreSQL backups: ~/katz-box-backups/postgres/
- GPG private-key recovery: ~/katz-box-backups/key-recovery/
- Encrypted environment backup: ~/katz-box-backups/
- Local secondary copy: ~/katz-box-backups/secondary-copy/

## Automatic schedule
- Daily at approximately 03:15 Europe/Berlin.
- 30-day retention.
- Encryption using the dedicated Katz-box GPG key.
- WSL must be running for scheduled backups.

## Recommended storage before hosting
1. External encrypted USB SSD.
2. Separate NAS or another computer.
3. Encrypted cloud storage in a separate account.
4. Offline protected GPG private-key recovery copy.

## Recovery
Verify the SHA-256 checksum, decrypt the backup,
and restore it into a separate PostgreSQL database.
Test account login, application data and authenticator functionality.

## Important
The current secondary copy is on the same computer.
It is not protection against disk or computer failure.
Never commit passwords, private keys or decrypted backups to Git.
