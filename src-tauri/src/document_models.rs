use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OrderDocumentData {
    pub contract_number: String,
    pub contract_date: String,
    pub delivery_city: String,
    pub packing: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ClientDocumentData {
    pub name_ru: String,
    pub name_en: String,
    pub address_ru: String,
    pub address_en: String,
    pub bin_ru: String,
    pub bin_en: String,
    pub bank_ru: String,
    pub bank_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DocumentItem {
    pub product_name: String,
    pub russian_name: Option<String>,
    pub article: String,
    pub tnved_code: Option<String>,
    pub quantity: f64,
    pub unit_price_usd: f64,
    pub total_price_usd: f64,
    pub unit_weight_kg: Option<f64>,
}
