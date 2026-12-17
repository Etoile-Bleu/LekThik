import { type FormEvent, useState } from 'react';
import { Link, useLocation, useNavigate, useSearchParams } from 'react-router-dom';

import { ApiError, loginUser } from '@lib/api';
import { useAuthStore } from '@lib/authStore';
import { safeNext, withNext } from '@lib/nextPath';

import '@components/AuthForm.css';

export function LoginPage() {
  const navigate = useNavigate();
  const location = useLocation();
  const [searchParams] = useSearchParams();
  const next = safeNext(searchParams.get('next'));
  const notice = (location.state as { notice?: string } | null)?.notice;
  const checkSession = useAuthStore((state) => state.checkSession);

  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [rememberMe, setRememberMe] = useState(false);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [needsVerification, setNeedsVerification] = useState(false);

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setError(null);
    setNeedsVerification(false);
    setIsSubmitting(true);

    try {
      await loginUser(email, password, rememberMe);
      await checkSession();
      navigate(next ?? '/dashboard');
    } catch (submitError) {
      setNeedsVerification(submitError instanceof ApiError && submitError.status === 403);
      setError(
        submitError instanceof ApiError ? submitError.message : 'Something went wrong, try again.'
      );
    } finally {
      setIsSubmitting(false);
    }
  }

  return (
    <div className="auth">
      <div className="auth__card">
        <div>
          <h1 className="auth__title">Sign in</h1>
          <p className="auth__subtitle">Pick up your boards where you left off.</p>
        </div>

        <form className="auth__form" onSubmit={handleSubmit}>
          <div className="auth__field">
            <label htmlFor="login-email">Email</label>
            <input
              id="login-email"
              name="email"
              type="email"
              autoComplete="email"
              required
              value={email}
              onChange={(event) => setEmail(event.target.value)}
            />
          </div>

          <div className="auth__field">
            <label htmlFor="login-password">Password</label>
            <input
              id="login-password"
              name="password"
              type="password"
              autoComplete="current-password"
              required
              value={password}
              onChange={(event) => setPassword(event.target.value)}
            />
          </div>

          <div className="auth__options">
            <label className="auth__remember" htmlFor="login-remember">
              <input
                id="login-remember"
                name="remember"
                type="checkbox"
                checked={rememberMe}
                onChange={(event) => setRememberMe(event.target.checked)}
              />
              Remember me
            </label>
            <Link className="auth__options-link" to="/forgot-password">
              Forgot your password?
            </Link>
          </div>

          {notice && !error && <p className="auth__success">{notice}</p>}
          {error && <p className="auth__error">{error}</p>}
          {needsVerification && (
            <p className="auth__aside">
              <Link to={withNext(`/verify-email?email=${encodeURIComponent(email)}`, next)}>
                Enter your verification code
              </Link>
            </p>
          )}

          <button className="auth__submit" type="submit" disabled={isSubmitting}>
            {isSubmitting ? 'Signing in...' : 'Sign in'}
          </button>
        </form>

        <p className="auth__switch">
          No account yet? <Link to={withNext('/signup', next)}>Create one</Link>
        </p>
      </div>
    </div>
  );
}
