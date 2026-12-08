use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientDto {
    pub client_id: i64,
    pub client_key: String,
    pub name_ru: String,
    pub name_en: String,
    pub address_ru: String,
    pub address_en: String,
    pub bin_ru: String,
    pub bin_en: String,
    pub bank_ru: String,
    pub bank_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderSummaryDto {
    pub order_id: i64,
    pub order_number: String,
    pub name: String,
    pub added_at: String,
    pub total_price_usd: f64,
    pub supplier_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderItemDto {
    pub order_item_id: i64,
    pub line_number: i64,
    pub part_id: Option<i64>,
    pub product_name: String,
    pub russian_name: Option<String>,
    pub article: String,
    pub quantity: f64,
    pub unit_price_usd: f64,
    pub total_price_usd: f64,
    pub unit_weight_kg: Option<f64>,
    pub total_weight_kg: Option<f64>,
    pub tnved_code: Option<String>,
    pub oktru_code: Option<String>,
    pub requires_identification_act: bool,
    pub identification_act_names: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderTaskDto {
    pub task_id: Option<i64>,
    pub title: String,
    pub is_completed: bool,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentDto {
    pub document_id: i64,
    pub order_id: i64,
    pub document_type: String,
    pub file_name: String,
    pub added_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderDto {
    pub order_id: i64,
    pub order_number: String,
    pub name: String,
    pub order_date: Option<String>,
    pub added_at: String,
    pub client_id: Option<i64>,
    pub contract_number: String,
    pub contract_date: String,
    pub delivery_city: String,
    pub packing: String,
    pub supplier_name: String,
    pub total_price_usd: f64,
    pub folder_path: Option<String>,
    pub items: Vec<OrderItemDto>,
    pub tasks: Vec<OrderTaskDto>,
    pub documents: Vec<DocumentDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartDto {
    pub part_id: i64,
    pub supplier_id: i64,
    pub supplier_name: Option<String>,
    pub article: String,
    pub original_name: String,
    pub russian_name: Option<String>,
    pub unit_weight_kg: Option<f64>,
    pub tnved_code: Option<String>,
    pub oktru_code: Option<String>,
    pub is_unconfirmed: bool,
    pub requires_identification_act: bool,
    pub identification_act_names: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActSummaryDto {
    pub act_id: i64,
    pub name: String,
    pub created_at: String,
    pub part_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActDto {
    pub act_id: i64,
    pub name: String,
    pub created_at: String,
    pub part_count: i64,
    pub parts: Vec<PartDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummaryDto {
    pub inserted: usize,
    pub updated: usize,
    pub attached: usize,
    pub skipped: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TnvedImportPreviewRowDto {
    pub article: String,
    pub current_code: Option<String>,
    pub imported_code: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TnvedImportPreviewDto {
    pub rows: Vec<TnvedImportPreviewRowDto>,
    pub new_codes: usize,
    pub conflicts: usize,
    pub unchanged: usize,
    pub unmatched: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TnvedImportResultDto {
    pub updated: usize,
    pub replaced: usize,
    pub unchanged: usize,
    pub unmatched: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslationResultDto {
    pub translated: usize,
    pub failed: usize,
    pub timed_out: bool,
    pub message: Option<String>,
    pub items: Vec<OrderItemDto>,
}
