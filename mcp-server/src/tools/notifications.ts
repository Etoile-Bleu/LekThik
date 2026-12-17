import { z } from 'zod';
import type { McpServer } from '@modelcontextprotocol/sdk/server/mcp.js';

import type { LekThikClient } from '../client.js';
import type { Inbox } from '../types.js';
import { json, ok } from './helpers.js';

export function registerNotificationTools(server: McpServer, client: LekThikClient): void {
  server.registerTool(
    'list_notifications',
    {
      title: 'List your notifications',
      description:
        'The latest 50 times a teammate mentioned you with @ in a card comment, newest first, ' +
        'each with the card, the board and a short excerpt, plus how many are still unread. ' +
        'Use the card id with get_card to read the whole conversation.',
      inputSchema: {},
      annotations: { readOnlyHint: true, openWorldHint: false },
    },
    async () => json(await client.request<Inbox>('GET', '/notifications'))
  );

  server.registerTool(
    'mark_notification_read',
    {
      title: 'Mark one notification as read',
      description: 'Marks one of your notifications as read. It stays in the list, without the unread mark.',
      inputSchema: {
        notification_id: z.string().uuid().describe('The notification to mark, from list_notifications.'),
      },
      annotations: { destructiveHint: false, idempotentHint: true, openWorldHint: false },
    },
    async ({ notification_id }) => {
      await client.request('POST', `/notifications/${notification_id}/read`);
      return ok(`Marked notification ${notification_id} as read.`);
    }
  );

  server.registerTool(
    'mark_all_notifications_read',
    {
      title: 'Mark every notification as read',
      description: 'Marks all of your notifications as read at once.',
      inputSchema: {},
      annotations: { destructiveHint: false, idempotentHint: true, openWorldHint: false },
    },
    async () => {
      await client.request('POST', '/notifications/read');
      return ok('Marked every notification as read.');
    }
  );
}
