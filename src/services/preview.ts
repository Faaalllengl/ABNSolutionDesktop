import type { Client, IdentificationAct, Order, OrderItem, Part } from '../types/models';

const clients: Client[] = [{
  clientId: 1, nameRu: 'ТОО «АгроТехника»', nameEn: 'AgroTechnica LLP',
  addressRu: 'г. Уральск, ул. Достык, 18', addressEn: '18 Dostyk St., Uralsk',
  binRu: 'БИН 120340012345', binEn: 'BIN 120340012345', bankRu: 'АО Народный банк', bankEn: 'Halyk Bank',
}];

const items: OrderItem[] = [
  { orderItemId: 501, lineNumber: 1, partId: 11, productName: 'Hex head bolt, M12 × 80', russianName: 'Болт с шестигранной головкой M12 × 80', article: 'GP-88124', quantity: 24, unitPriceUsd: 2.75, totalPriceUsd: 66, unitWeightKg: 0.15, totalWeightKg: 3.6, tnvedCode: '7318 15', oktruCode: '25.94.11', requiresIdentificationAct: true, identificationActNames: 'Акт № 14/26' },
  { orderItemId: 502, lineNumber: 2, partId: 12, productName: 'Bearing, tapered roller', russianName: '', article: 'BR-2048', quantity: 4, unitPriceUsd: 38.5, totalPriceUsd: 154, unitWeightKg: 1.2, totalWeightKg: 4.8, tnvedCode: '', oktruCode: '', requiresIdentificationAct: false, identificationActNames: '' },
  { orderItemId: 503, lineNumber: 3, partId: 13, productName: 'Washer, flat, stainless steel', russianName: 'Шайба плоская из нержавеющей стали', article: 'WS-0019', quantity: 50, unitPriceUsd: 0.82, totalPriceUsd: 41, unitWeightKg: 0, totalWeightKg: 0, tnvedCode: '7318 22', oktruCode: '', requiresIdentificationAct: false, identificationActNames: '' },
  { orderItemId: 504, lineNumber: 4, partId: 14, productName: 'Hydraulic hose assembly', russianName: '', article: 'HYD-5520', quantity: 2, unitPriceUsd: 64.9, totalPriceUsd: 129.8, unitWeightKg: null, totalWeightKg: null, tnvedCode: '4009 22', oktruCode: '22.19.30', requiresIdentificationAct: false, identificationActNames: '' },
  { orderItemId: 505, lineNumber: 5, partId: 15, productName: 'Cotter pin, zinc plated', russianName: 'Шплинт оцинкованный', article: 'CP-441', quantity: 12, unitPriceUsd: 1.25, totalPriceUsd: 15, unitWeightKg: 0.01, totalWeightKg: 0.12, tnvedCode: '7318 24', oktruCode: '25.94.11', requiresIdentificationAct: false, identificationActNames: '' },
];

const order: Order = {
  orderId: 101, orderNumber: 'GP-0426', name: 'Запчасти для сеялки 8200', orderDate: '2026-11-28', addedAt: '2026-12-02 09:42:00', clientId: 1,
  contractNumber: '014/26', contractDate: '2026-11-27', deliveryCity: 'Уральск', packing: 'Коробка', supplierName: 'Great Plains', totalPriceUsd: 405.8, folderPath: '…\\orders\\101',
  items, tasks: [{ taskId: 1, title: 'Подтвердить срок поставки', isCompleted: false }, { taskId: 2, title: 'Проверить упаковочный лист', isCompleted: true }],
  documents: [{ documentId: 1, orderId: 101, documentType: 'contract_original', fileName: 'GP-0426.pdf', addedAt: '2026-12-02' }, { documentId: 2, orderId: 101, documentType: 'invoice', fileName: 'Invoice.xlsx', addedAt: '2026-12-02' }],
};

const parts: Part[] = items.map((item, index) => ({
  partId: item.partId ?? index + 1, supplierId: 1, supplierName: 'Great Plains', article: item.article,
  originalName: item.productName, russianName: item.russianName || null, unitWeightKg: item.unitWeightKg ?? null,
  tnvedCode: item.tnvedCode || null, oktruCode: item.oktruCode || null, isUnconfirmed: false,
  requiresIdentificationAct: item.requiresIdentificationAct, identificationActNames: item.identificationActNames,
}));

let acts: IdentificationAct[] = [{ actId: 14, name: 'Акт идентификации № 14/26', createdAt: '2026-11-29 14:10:00', partCount: 1, parts: [parts[0]] }];
let lastOrderId = 110;

function clone<T>(value: T): T { return structuredClone(value); }

export async function previewInvoke<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
  switch (command) {
    case 'orders_list': return [{ orderId: 101, orderNumber: order.orderNumber, name: order.name, addedAt: order.addedAt, totalPriceUsd: order.totalPriceUsd, supplierName: order.supplierName }] as T;
    case 'clients_list': return clone(clients) as T;
    case 'order_get': return clone(order) as T;
    case 'order_import_pdf': {
      const input = args;
      const created = { ...clone(order), orderId: ++lastOrderId, name: String(input.name || 'Новый заказ из PDF'), orderNumber: String(input.orderNumber || `GP-${lastOrderId}`), items: [] };
      return { order: created, summary: { inserted: 0, updated: 0, attached: 0, skipped: 0 } } as T;
    }
    case 'order_update': {
      const payload = args.update as Order;
      Object.assign(order, payload);
      order.totalPriceUsd = order.items.reduce((sum, item) => sum + item.totalPriceUsd, 0);
      return clone(order) as T;
    }
    case 'order_delete': return undefined as T;
    case 'order_item_delete': {
      const itemId = Number(args.orderItemId);
      order.items = order.items.filter((item) => item.orderItemId !== itemId);
      return { totalPriceUsd: order.items.reduce((sum, item) => sum + item.totalPriceUsd, 0) } as T;
    }
    case 'order_set_identification_targets': {
      const selected = new Set(args.orderItemIds as number[]);
      order.items.forEach((item) => { if (selected.has(item.orderItemId)) item.requiresIdentificationAct = true; });
      return { selected: selected.size, flaggedPartIds: [] } as T;
    }
    case 'order_import_identification_targets': return { inserted: 0, updated: 0, attached: 2, skipped: 1 } as T;
    case 'order_document_add': return undefined as T;
    case 'order_generate_documents': return { files: ['Contract.docx', 'Invoice.xlsx', 'Packing list.xlsx'], warnings: [] } as T;
    case 'order_translate': {
      let translated = 0;
      order.items = order.items.map((item) => {
        if (item.russianName) return item;
        translated += 1;
        return { ...item, russianName: `Перевод: ${item.productName}` };
      });
      return { translated, failed: 0, timedOut: false, items: clone(order.items) } as T;
    }
    case 'catalog_search': {
      const query = String(args.query ?? '').toLocaleLowerCase('ru');
      return clone(parts.filter((part) => `${part.article} ${part.originalName} ${part.russianName}`.toLocaleLowerCase('ru').includes(query))) as T;
    }
    case 'catalog_update_part': {
      const partId = Number(args.partId);
      const part = parts.find((value) => value.partId === partId);
      if (!part) throw new Error('Деталь не найдена');
      Object.assign(part, args.update);
      return clone(part) as T;
    }
    case 'catalog_set_act_requirement': {
      const part = parts.find((value) => value.partId === Number(args.partId));
      if (!part) throw new Error('Деталь не найдена');
      part.requiresIdentificationAct = Boolean(args.required);
      return clone(part) as T;
    }
    case 'catalog_create_update_template': return { fileName: 'BaseUpdate_20261204_120000.xlsx' } as T;
    case 'catalog_import_update': return { inserted: 2, updated: 3, attached: 0, skipped: 1 } as T;
    case 'catalog_preview_tnved_import': return { rows: [], newCodes: 0, conflicts: 0, unchanged: 0, unmatched: 0 } as T;
    case 'catalog_apply_tnved_import': return { updated: 0, replaced: 0, unchanged: 0, unmatched: 0 } as T;
    case 'acts_list': return clone(acts.map(({ actId, name, createdAt, partCount }) => ({ actId, name, createdAt, partCount }))) as T;
    case 'act_get': {
      const act = acts.find((value) => value.actId === Number(args.actId));
      if (!act) throw new Error('Акт не найден');
      return clone(act) as T;
    }
    case 'act_create': {
      const act: IdentificationAct = { actId: ++lastOrderId, name: String(args.name), createdAt: new Date().toISOString(), partCount: 0, parts: [] };
      acts.push(act);
      return clone(act) as T;
    }
    case 'act_delete': acts = acts.filter((act) => act.actId !== Number(args.actId)); return undefined as T;
    case 'act_add_part': {
      const act = acts.find((value) => value.actId === Number(args.actId));
      const part = parts.find((value) => value.partId === Number(args.partId));
      if (!act || !part) throw new Error('Акт или деталь не найдены');
      if (!act.parts.some((value) => value.partId === part.partId)) act.parts.push(clone(part));
      act.partCount = act.parts.length;
      return undefined as T;
    }
    case 'act_remove_part': {
      const act = acts.find((value) => value.actId === Number(args.actId));
      if (act) { act.parts = act.parts.filter((part) => part.partId !== Number(args.partId)); act.partCount = act.parts.length; }
      return undefined as T;
    }
    case 'act_import_xlsx': return { inserted: 1, updated: 0, attached: 1, skipped: 0 } as T;
    default: throw new Error(`Preview-only command is not mapped: ${command}`);
  }
}
