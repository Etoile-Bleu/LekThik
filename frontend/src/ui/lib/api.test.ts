import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import {
  ApiError,
  getCurrentUser,
  loginUser,
  logoutUser,
  registerUser,
  requestPasswordReset,
  resendVerification,
  resetPassword,
  verifyEmail,
} from './api';

function jsonResponse(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json' },
  });
}

describe('api', () => {
  beforeEach(() => {
    vi.stubGlobal('fetch', vi.fn());
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('sends credentials and a JSON content type on every request', async () => {
    vi.mocked(fetch).mockResolvedValueOnce(jsonResponse(200, {}));

    await registerUser('mathéo@example.com', 'test-fixture-password', 'matheo');

    expect(fetch).toHaveBeenCalledWith(
      expect.stringContaining('/api/users/register'),
      expect.objectContaining({
        method: 'POST',
        credentials: 'include',
        headers: expect.objectContaining({ 'Content-Type': 'application/json' }) as unknown,
        body: JSON.stringify({
          email: 'mathéo@example.com',
          password: 'test-fixture-password',
          username: 'matheo',
        }),
      })
    );
  });

  it('posts to the login endpoint', async () => {
    vi.mocked(fetch).mockResolvedValueOnce(jsonResponse(200, {}));

    await loginUser('mathéo@example.com', 'test-fixture-password');

    expect(fetch).toHaveBeenCalledWith(
      expect.stringContaining('/api/auth/login'),
      expect.objectContaining({ method: 'POST' })
    );
  });

  it('sends remember_me with the login', async () => {
    vi.mocked(fetch).mockResolvedValueOnce(jsonResponse(200, {}));
    vi.mocked(fetch).mockResolvedValueOnce(jsonResponse(200, {}));

    await loginUser('mathéo@example.com', 'test-fixture-password', true);
    await loginUser('mathéo@example.com', 'test-fixture-password');

    const bodies = vi
      .mocked(fetch)
      .mock.calls.slice(-2)
      .map(([, init]) => JSON.parse(String(init?.body)) as { remember_me: boolean });
    expect(bodies.map((body) => body.remember_me)).toEqual([true, false]);
  });

  it('posts to the logout endpoint', async () => {
    vi.mocked(fetch).mockResolvedValueOnce(jsonResponse(200, {}));

    await logoutUser();

    expect(fetch).toHaveBeenCalledWith(
      expect.stringContaining('/api/auth/logout'),
      expect.objectContaining({ method: 'POST' })
    );
  });

  it('returns the current user on success', async () => {
    const user = { id: '1', email: 'mathéo@example.com', username: 'matheo' };
    vi.mocked(fetch).mockResolvedValueOnce(jsonResponse(200, user));

    await expect(getCurrentUser()).resolves.toEqual(user);
  });

  it('throws an ApiError carrying the server message on failure', async () => {
    vi.mocked(fetch).mockResolvedValueOnce(jsonResponse(401, { message: 'invalid credentials' }));

    await expect(loginUser('mathéo@example.com', 'wrong')).rejects.toMatchObject({
      status: 401,
      message: 'invalid credentials',
    });
  });

  it('falls back to a generic message when the error body has no message', async () => {
    vi.mocked(fetch).mockResolvedValueOnce(new Response(null, { status: 500 }));

    const error = await loginUser('mathéo@example.com', 'wrong').catch((caught: unknown) => caught);

    expect(error).toBeInstanceOf(ApiError);
    expect((error as ApiError).message).toContain('500');
  });

  it('posts the email and code to the verify email endpoint', async () => {
    vi.mocked(fetch).mockResolvedValueOnce(new Response(null, { status: 204 }));

    await verifyEmail('matheo@example.com', '123456');

    expect(fetch).toHaveBeenCalledWith(
      expect.stringContaining('/api/auth/verify-email'),
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({ email: 'matheo@example.com', code: '123456' }),
      })
    );
  });

  it('posts the email to the resend verification endpoint', async () => {
    vi.mocked(fetch).mockResolvedValueOnce(new Response(null, { status: 204 }));

    await resendVerification('matheo@example.com');

    expect(fetch).toHaveBeenCalledWith(
      expect.stringContaining('/api/auth/resend-verification'),
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({ email: 'matheo@example.com' }),
      })
    );
  });

  it('posts the email to the forgot password endpoint', async () => {
    vi.mocked(fetch).mockResolvedValueOnce(new Response(null, { status: 204 }));

    await requestPasswordReset('matheo@example.com');

    expect(fetch).toHaveBeenCalledWith(
      expect.stringContaining('/api/auth/forgot-password'),
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({ email: 'matheo@example.com' }),
      })
    );
  });

  it('posts the email, code and new password to the reset password endpoint', async () => {
    vi.mocked(fetch).mockResolvedValueOnce(new Response(null, { status: 204 }));

    await resetPassword('matheo@example.com', '123456', 'a-new-strong-password');

    expect(fetch).toHaveBeenCalledWith(
      expect.stringContaining('/api/auth/reset-password'),
      expect.objectContaining({
        method: 'POST',
        body: JSON.stringify({
          email: 'matheo@example.com',
          code: '123456',
          password: 'a-new-strong-password',
        }),
      })
    );
  });
});
