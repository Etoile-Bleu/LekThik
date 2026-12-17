import { useState } from 'react';

import { useNotificationStore } from '@lib/notificationStore';

import { BellIcon } from '../ui/Icons';
import { NotificationsDialog } from './NotificationsDialog';
import './NotificationsButton.css';

export function NotificationsButton() {
  const unread = useNotificationStore((state) => state.unread);
  const [open, setOpen] = useState(false);

  return (
    <>
      <button
        type="button"
        className="icon-button notifications-button"
        aria-label={unread > 0 ? `Notifications, ${unread} unread` : 'Notifications'}
        onClick={() => setOpen(true)}
      >
        <BellIcon size={20} />
        {unread > 0 && (
          <span className="notifications-button__count" aria-hidden="true">
            {unread > 9 ? '9+' : unread}
          </span>
        )}
      </button>
      <NotificationsDialog open={open} onClose={() => setOpen(false)} />
    </>
  );
}
