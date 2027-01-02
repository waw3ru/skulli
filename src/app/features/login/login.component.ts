import { Component, OnInit, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { Router } from '@angular/router';
import { AppStateService } from '../../core/app-state.service';
import { TauriApiService, extractError } from '../../core/tauri-api.service';

@Component({
  selector: 'app-login',
  standalone: true,
  imports: [FormsModule],
  template: `
    <div class="auth-page">
      <div class="auth-card card">
        <div class="auth-brand">
          <div class="brand-mark" aria-hidden="true">S</div>
          <div>
            <h1>Skulli</h1>
            <p class="subtitle">Offline School Management</p>
          </div>
        </div>

        @if (!api.isTauri) {
          <div class="banner banner-warn" role="status">
            Running outside the Tauri desktop window. Open Skulli via Tauri to connect to SQLite.
          </div>
        }

        @if (error()) {
          <div class="banner banner-error" role="alert">{{ error() }}</div>
        }

        @if (state.needsBootstrap()) {
          <form (ngSubmit)="submitBootstrap()" class="auth-form" aria-labelledby="setup-heading">
            <h2 id="setup-heading">First-run setup</h2>
            <p class="hint">Create the initial Administrator account to get started.</p>

            <div class="field">
              <label for="setup-display">Full name <span aria-hidden="true">*</span></label>
              <input
                id="setup-display"
                name="displayName"
                type="text"
                [(ngModel)]="displayName"
                autocomplete="name"
                required
              />
            </div>

            <div class="field">
              <label for="setup-username">Username <span aria-hidden="true">*</span></label>
              <input
                id="setup-username"
                name="username"
                type="text"
                [(ngModel)]="username"
                autocomplete="username"
                autocorrect="off"
                autocapitalize="none"
                spellcheck="false"
                required
              />
            </div>

            <div class="field">
              <label for="setup-password">Password <span aria-hidden="true">*</span></label>
              <div class="pw-row">
                <input
                  id="setup-password"
                  name="password"
                  [type]="showPassword() ? 'text' : 'password'"
                  [(ngModel)]="password"
                  autocomplete="new-password"
                  minlength="8"
                  aria-describedby="pw-help"
                  required
                />
                <button
                  type="button"
                  class="btn btn-secondary btn-sm"
                  [attr.aria-pressed]="showPassword()"
                  (click)="showPassword.set(!showPassword())"
                >
                  {{ showPassword() ? 'Hide' : 'Show' }}
                </button>
              </div>
              <span id="pw-help" class="hint">At least 8 characters.</span>
            </div>

            <button type="submit" class="btn btn-copper" [disabled]="busy()">
              {{ busy() ? 'Creating account…' : 'Create Admin Account' }}
            </button>
          </form>
        } @else {
          <form (ngSubmit)="submitLogin()" class="auth-form" aria-labelledby="signin-heading">
            <h2 id="signin-heading">Sign in</h2>

            <div class="field">
              <label for="login-username">Username <span aria-hidden="true">*</span></label>
              <input
                id="login-username"
                name="username"
                type="text"
                [(ngModel)]="username"
                autocomplete="username"
                autocorrect="off"
                autocapitalize="none"
                spellcheck="false"
                required
              />
            </div>

            <div class="field">
              <label for="login-password">Password <span aria-hidden="true">*</span></label>
              <div class="pw-row">
                <input
                  id="login-password"
                  name="password"
                  [type]="showPassword() ? 'text' : 'password'"
                  [(ngModel)]="password"
                  autocomplete="current-password"
                  required
                />
                <button
                  type="button"
                  class="btn btn-secondary btn-sm"
                  [attr.aria-pressed]="showPassword()"
                  (click)="showPassword.set(!showPassword())"
                >
                  {{ showPassword() ? 'Hide' : 'Show' }}
                </button>
              </div>
            </div>

            <button type="submit" class="btn btn-primary" [disabled]="busy()">
              {{ busy() ? 'Signing in…' : 'Sign in' }}
            </button>
          </form>
        }
      </div>
    </div>
  `,
  styles: `
    .auth-page {
      min-height: 100vh;
      display: grid;
      place-items: center;
      padding: 1.5rem;
      background:
        radial-gradient(circle at 18% 20%, rgba(200, 104, 44, 0.16), transparent 40%),
        linear-gradient(135deg, var(--plum-950) 0%, var(--plum-800) 100%);
    }

    .auth-card {
      width: min(100%, 420px);
      padding: 1.75rem 2rem;
      display: flex;
      flex-direction: column;
      gap: 1.1rem;
    }

    .auth-brand {
      display: flex;
      align-items: center;
      gap: 0.85rem;
    }

    .brand-mark {
      width: 44px;
      height: 44px;
      border-radius: 12px;
      background: var(--copper-500);
      color: #fff;
      font-weight: 800;
      font-size: 1.4rem;
      display: grid;
      place-items: center;
    }

    h1 {
      margin: 0;
      font-size: 1.45rem;
      color: var(--plum-900);
    }

    h2 {
      margin: 0;
      font-size: 1.1rem;
      color: var(--plum-900);
    }

    .subtitle {
      margin: 0;
      font-size: 0.82rem;
      color: var(--ink-500);
    }

    .auth-form {
      display: flex;
      flex-direction: column;
      gap: 0.9rem;
    }

    .hint {
      margin: 0;
      font-size: 0.8rem;
      color: var(--ink-500);
    }

    .pw-row {
      display: grid;
      grid-template-columns: 1fr auto;
      gap: 0.45rem;
    }

    .pw-row input {
      width: 100%;
    }
  `,
})
export class LoginComponent implements OnInit {
  readonly state = inject(AppStateService);
  readonly api = inject(TauriApiService);
  private readonly router = inject(Router);

  username = '';
  displayName = '';
  password = '';
  readonly showPassword = signal(false);
  readonly busy = signal(false);
  readonly error = signal<string | null>(null);

  async ngOnInit(): Promise<void> {
    if (!this.state.authLoaded()) {
      await this.state.refreshAuth();
    }
    if (this.state.user()) {
      await this.router.navigateByUrl('/settings');
    }
  }

  async submitBootstrap(): Promise<void> {
    this.error.set(null);
    if (!this.username.trim() || !this.displayName.trim() || this.password.length < 8) {
      this.error.set('Please fill in all fields (password must be at least 8 characters).');
      return;
    }
    this.busy.set(true);
    try {
      const user = await this.api.authBootstrapAdmin(
        this.username.trim(),
        this.displayName.trim(),
        this.password
      );
      this.state.setSession(user);
      await this.state.refreshShell();
      await this.router.navigateByUrl('/import');
    } catch (err) {
      this.error.set(extractError(err));
    } finally {
      this.busy.set(false);
    }
  }

  async submitLogin(): Promise<void> {
    this.error.set(null);
    if (!this.username.trim() || !this.password) {
      this.error.set('Please enter your username and password.');
      return;
    }
    this.busy.set(true);
    try {
      const user = await this.api.authLogin(this.username.trim(), this.password);
      this.state.setSession(user);
      await this.state.refreshShell();
      await this.router.navigateByUrl('/settings');
    } catch (err) {
      this.error.set(extractError(err));
    } finally {
      this.busy.set(false);
    }
  }
}
