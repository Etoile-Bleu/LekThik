import { useNavigate } from 'react-router-dom';

import { useNotificationStore } from '@lib/notificationStore';
import type { AppNotification } from '@lib/notificationsApi';
import { nameOf, relativeTime } from '@lib/timeline';

import { Dialog } from '../ui/Dialog';
import './NotificationsDialog.css';

interface NotificationsDialogProps {
  open: boolean;
  onClose: () => void;
}

export function NotificationsDialog({ open, onClose }: NotificationsDialogProps) {
  const navigate = useNavigate();
  const items = useNotificationStore((state) => state.items);
  const unread = useNotificationStore((state) => state.unread);
  const markRead = useNotificationStore((state) => state.markRead);
  const markAllRead = useNotificationStore((state) => state.markAllRead);

  function openCard(item: AppNotification) {
    void markRead(item.id);
    onClose();
    navigate(`/b/${item.board_id}?card=${item.card_id}`);
  }

  return (
    <Dialog open={open} onClose={onClose} title="Notifications" size="md">
      <div className="notifications">
        <div className="notifications__head">
          <h2 className="notifications__title">Notifications</h2>
          {unread > 0 && (
            <button
              type="button"
              className="notifications__read-all"
              onClick={() => void markAllRead()}
            >
              Mark all as read
            </button>
          )}
        </div>
        {items.length === 0 ? (
          <p className="notifications__empty">
            Nothing yet. When a teammate mentions you with @ in a card comment, it shows up here.
          </p>
        ) : (
          <ul className="notifications__list">
            {items.map((item) => (
              <li key={item.id}>
                <button
                  type="button"
                  className={`notification${item.read ? '' : ' notification--unread'}`}
                  onClick={() => openCard(item)}
                >
                  <span className="notification__line">
                    <strong>{nameOf(item.actor)}</strong> mentioned you on{' '}
                    <strong>{item.card_title}</strong>
                    {!item.read && <span className="sr-only"> (unread)</span>}
                  </span>
                  <span className="notification__excerpt">{item.excerpt}</span>
                  <span className="notification__meta">
                    {item.board_name} · {relativeTime(item.created_at)}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
    </Dialog>
  );
}
