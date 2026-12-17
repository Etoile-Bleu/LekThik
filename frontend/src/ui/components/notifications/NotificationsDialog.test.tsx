import { fireEvent, render, screen } from '@testing-library/react';
import { MemoryRouter, Route, Routes, useLocation } from 'react-router-dom';
import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('@lib/notificationsApi');

import { useNotificationStore } from '@lib/notificationStore';
import * as api from '@lib/notificationsApi';
import type { AppNotification } from '@lib/notificationsApi';

import { NotificationsDialog } from './NotificationsDialog';

const unreadMention: AppNotification = {
  id: 'n1',
  kind: 'mention',
  actor: { id: 'u1', username: 'alice' },
  card_id: 'c1',
  card_title: 'Ship it',
  board_id: 'b1',
  board_name: 'Roadmap',
  excerpt: 'Hey @wen, could you review this?',
  created_at: '2026-10-28T10:00:00Z',
  read: false,
};

function Where() {
  const location = useLocation();
  return <p data-testid="where">{`${location.pathname}${location.search}`}</p>;
}

function renderDialog(onClose = vi.fn()) {
  render(
    <MemoryRouter initialEntries={['/dashboard']}>
      <NotificationsDialog open onClose={onClose} />
      <Routes>
        <Route path="*" element={<Where />} />
      </Routes>
    </MemoryRouter>
  );
  return onClose;
}

describe('NotificationsDialog', () => {
  beforeEach(() => {
    vi.resetAllMocks();
    vi.mocked(api.markNotificationRead).mockResolvedValue();
    vi.mocked(api.markAllNotificationsRead).mockResolvedValue();
    useNotificationStore.getState().reset();
  });

  it('explains how to get a notification when there are none', () => {
    renderDialog();

    expect(screen.getByText(/mentions you with @/i)).toBeInTheDocument();
  });

  it('says who mentioned you, where, and what they wrote', () => {
    useNotificationStore.setState({ items: [unreadMention], unread: 1 });
    renderDialog();

    expect(screen.getByText('alice')).toBeInTheDocument();
    expect(screen.getByText('Ship it')).toBeInTheDocument();
    expect(screen.getByText('Hey @wen, could you review this?')).toBeInTheDocument();
    expect(screen.getByText(/Roadmap/)).toBeInTheDocument();
  });

  it('opens the card on its board, marks it read and closes', () => {
    useNotificationStore.setState({ items: [unreadMention], unread: 1 });
    const onClose = renderDialog();

    fireEvent.click(screen.getByRole('button', { name: /alice mentioned you/i }));

    expect(screen.getByTestId('where')).toHaveTextContent('/b/b1?card=c1');
    expect(api.markNotificationRead).toHaveBeenCalledWith('n1');
    expect(onClose).toHaveBeenCalled();
  });

  it('marks everything as read from one button, shown only while something is unread', () => {
    useNotificationStore.setState({ items: [unreadMention], unread: 1 });
    renderDialog();

    fireEvent.click(screen.getByRole('button', { name: 'Mark all as read' }));

    expect(api.markAllNotificationsRead).toHaveBeenCalled();
    expect(screen.queryByRole('button', { name: 'Mark all as read' })).not.toBeInTheDocument();
  });
});
