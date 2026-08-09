-- Renomeia a coluna password para password_hash
ALTER TABLE users RENAME COLUMN password TO password_hash;
