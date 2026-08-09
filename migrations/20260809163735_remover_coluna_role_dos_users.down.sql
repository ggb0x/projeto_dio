-- Re-adiciona a coluna role na tabela users
ALTER TABLE users ADD COLUMN role VARCHAR(20) NOT NULL CHECK (role IN ('USER', 'ADMIN')) DEFAULT 'USER';
