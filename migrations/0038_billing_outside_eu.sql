-- Whether the person's subscription was bought as a buyer outside the EU: tax is added to its
-- price, and the Billing screen says so.
ALTER TABLE billing_customers ADD COLUMN outside_eu boolean NOT NULL DEFAULT false;
