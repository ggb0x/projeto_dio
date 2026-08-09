-- Create assets table
CREATE TABLE assets(
    asset_id SERIAL PRIMARY KEY,
    name VARCHAR(255) NOT NULL,
    value DECIMAL(12, 4) NOT NULL
);

CREATE TABLE users(
    user_id SERIAL PRIMARY KEY,
    username VARCHAR(255) NOT NULL UNIQUE,
    password VARCHAR(255) NOT NULL,
    role VARCHAR(20) NOT NULL CHECK (role IN ('USER', 'ADMIN')) DEFAULT 'USER'
);

CREATE TABLE user_assets (  
    asset_id INT NOT NULL,
    user_id INT NOT NULL,
    quantity DECIMAL(18, 8) NOT NULL,
    purchase_price DECIMAL(12, 4) NOT NULL,
    purchase_date DATE NOT NULL,
    PRIMARY KEY (asset_id, user_id),
    FOREIGN KEY (asset_id) REFERENCES assets(asset_id) ON DELETE RESTRICT,
    FOREIGN KEY (user_id) REFERENCES users(user_id) ON DELETE RESTRICT
);