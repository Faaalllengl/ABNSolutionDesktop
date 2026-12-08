export type AppErrorCode =
  | 'validation' | 'notFound' | 'conflict' | 'unsupportedFile' | 'fileTooLarge'
  | 'invalidSignature' | 'importParse' | 'database' | 'io' | 'externalService'
  | 'timeout' | 'internal';

export interface AppErrorDto {
  code: AppErrorCode;
  message: string;
  retryable: boolean;
  field?: string;
}

export interface Client {
  clientId: number;
  nameRu: string;
  nameEn: string;
  addressRu: string;
  addressEn: string;
  binRu: string;
  binEn: string;
  bankRu: string;
  bankEn: string;
}

export interface OrderSummary {
  orderId: number;
  orderNumber: string;
  name: string;
  addedAt: string;
  totalPriceUsd: number;
  supplierName: string;
}

export interface OrderTask {
  taskId?: number;
  title: string;
  isCompleted: boolean;
  completedAt?: string | null;
}

export interface OrderItem {
  orderItemId: number;
  lineNumber: number;
  partId?: number | null;
  productName: string;
  russianName?: string | null;
  article: string;
  quantity: number;
  unitPriceUsd: number;
  totalPriceUsd: number;
  unitWeightKg?: number | null;
  totalWeightKg?: number | null;
  tnvedCode?: string | null;
  oktruCode?: string | null;
  requiresIdentificationAct: boolean;
  identificationActNames: string;
}

export type DocumentType = 'contract_original' | 'contract_signed' | 'invoice' | 'packing' | 'gtd' | 'permit' | 'other';
export interface OrderDocument {
  documentId: number;
  orderId: number;
  documentType: DocumentType;
  fileName: string;
  addedAt: string;
}

export interface Order {
  orderId: number;
  orderNumber: string;
  name: string;
  orderDate: string | null;
  addedAt: string;
  clientId: number | null;
  contractNumber: string;
  contractDate: string;
  deliveryCity: string;
  packing: string;
  supplierName: string;
  totalPriceUsd: number;
  folderPath?: string;
  items: OrderItem[];
  tasks: OrderTask[];
  documents: OrderDocument[];
}

export interface Part {
  partId: number;
  supplierId: number;
  supplierName?: string;
  article: string;
  originalName: string;
  russianName: string | null;
  unitWeightKg: number | null;
  tnvedCode: string | null;
  oktruCode: string | null;
  isUnconfirmed: boolean;
  requiresIdentificationAct: boolean;
  identificationActNames: string;
}

export interface IdentificationActSummary {
  actId: number;
  name: string;
  createdAt: string;
  partCount: number;
}

export interface IdentificationAct extends IdentificationActSummary {
  parts: Part[];
}

export interface ImportSummary {
  inserted: number;
  updated: number;
  attached: number;
  skipped: number;
}

export interface TnvedImportPreviewRow {
  article: string;
  currentCode: string | null;
  importedCode: string;
  status: 'new' | 'conflict' | 'unchanged' | 'unmatched';
}

export interface TnvedImportPreview {
  rows: TnvedImportPreviewRow[];
  newCodes: number;
  conflicts: number;
  unchanged: number;
  unmatched: number;
}

export interface TnvedImportResult {
  updated: number;
  replaced: number;
  unchanged: number;
  unmatched: number;
}

export interface TranslationResult {
  translated: number;
  failed: number;
  timedOut: boolean;
  message?: string;
  items: OrderItem[];
}

export type Screen = 'home' | 'base' | 'acts' | 'order';
