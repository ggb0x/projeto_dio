-- Renomeia a coluna password_hash para password
ALTER TABLE users RENAME COLUMN password_hash TO password;
