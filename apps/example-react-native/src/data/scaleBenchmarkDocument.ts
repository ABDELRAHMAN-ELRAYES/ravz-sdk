import { hexId, posKey } from '../utils/id';

/**
 * Deterministic synthetic scale document generator (`100`, `1,000`, `5,000`, `10,000` blocks)
 * including headings, paragraphs, checklists, and a custom metric card for real E2E & perf verification.
 */
export function buildScaleBenchmarkDocumentJson(count: number): string {
  const blocks = [];
  for (let i = 1; i <= count; i++) {
    const id = hexId(i);
    const position = posKey(i);
    if (i === 500 || (count < 500 && i === 2)) {
      blocks.push({
        id,
        type: 'tally.metric_card',
        parentId: null,
        position,
        properties: { score: 94.2, trend: 'up', label: `Milestone Card #${i}` },
        content: [{ kind: 'text', text: `Scale block #${i} metric notes`, marks: [] }],
      });
      continue;
    }
    const kindMod = i % 10;
    const type =
      kindMod === 1
        ? 'core.heading'
        : kindMod === 4
          ? 'core.todo_item'
          : kindMod === 7
            ? 'core.bullet_list_item'
            : 'core.paragraph';
    const properties =
      type === 'core.heading'
        ? { level: i === 1 ? 1 : 2 }
        : type === 'core.todo_item'
          ? { checked: i % 20 === 4 }
          : {};
    blocks.push({
      id,
      type,
      parentId: null,
      position,
      properties,
      content: [
        {
          kind: 'text',
          text:
            i === 1
              ? `Scale Benchmark Document (${count.toLocaleString()} blocks)`
              : i === 2
                ? 'مرحبا بالعالم — Arabic BiDi block inside large document'
                : `Block #${i} — Editable block content at index ${i}`,
          marks: [],
        },
      ],
    });
  }

  return JSON.stringify({
    schemaVersion: 1,
    documentId: hexId(count),
    metadata: { title: `Ravz Benchmark (${count.toLocaleString()} Blocks)` },
    deletedBlockIds: [],
    blocks,
  });
}
