import type { Client, ImportSummary, Order, OrderSummary, OrderTask, TranslationResult } from '../types/models';
import { invokeApp } from './tauri';

export const ordersApi = {
  list: () => invokeApp<OrderSummary[]>('orders_list'),
  get: (orderId: number) => invokeApp<Order>('order_get', { orderId }),
  clients: () => invokeApp<Client[]>('clients_list'),
  importPdf: (input: { filePath: string; name: string; orderNumber: string; clientId: number; contractNumber: string; contractDate: string; deliveryCity: string; packing: string }) =>
    invokeApp<{ order: Order; summary: ImportSummary }>('order_import_pdf', input),
  update: (order: Order) => invokeApp<Order>('order_update', { orderId: order.orderId, update: order }),
  delete: (orderId: number) => invokeApp<void>('order_delete', { orderId }),
  deleteItem: (orderId: number, orderItemId: number) => invokeApp<{ totalPriceUsd: number }>('order_item_delete', { orderId, orderItemId }),
  setIdentificationTargets: (orderId: number, orderItemIds: number[]) =>
    invokeApp<{ selected: number; flaggedPartIds: number[] }>('order_set_identification_targets', { orderId, orderItemIds }),
  importIdentificationTargets: (orderId: number, filePath: string) =>
    invokeApp<ImportSummary>('order_import_identification_targets', { orderId, filePath }),
  addDocument: (orderId: number, documentType: string, filePath: string) =>
    invokeApp<void>('order_document_add', { orderId, documentType, filePath }),
  generateDocuments: (orderId: number) => invokeApp<{ files: string[]; warnings: string[] }>('order_generate_documents', { orderId }),
  translate: (orderId: number) => invokeApp<TranslationResult>('order_translate', { orderId }),
  tasks: (tasks: OrderTask[]) => tasks,
};
