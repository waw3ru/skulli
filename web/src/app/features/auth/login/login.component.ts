import {Component} from '@angular/core';
import {Router} from '@angular/router';
import {FormsModule} from '@angular/forms';
import {AuthService} from '../../../core/services/auth.service';

@Component({
  selector: 'app-login',
  standalone: true,
  imports: [FormsModule],
  template: `
    <div class="login">
      <div class="card">
        <div class="brand">Skulli</div>
        <h2>Sign in</h2>
        <p class="sub">School Management System</p>
        <form (ngSubmit)="onSubmit()" #f="ngForm">
          <div class="field">
            <label>Username</label>
            <input name="username" [(ngModel)]="model.username" required placeholder="e.g. admin" />
          </div>
          <div class="field">
            <label>Password</label>
            <input name="password" [(ngModel)]="model.password" type="password" required placeholder="••••••••" />
          </div>
          <button type="submit" class="btn" [disabled]="loading">Sign in</button>
          @if (error) {
            <p class="error">{{ error }}</p>
          }
        </form>
        <p class="hint">Default demo credentials: admin / admin</p>
      </div>
    </div>
  `,
  styles: [`
    :host { display: block; height: 100vh; background: #6b2a4a; display: flex; align-items: center; justify-content: center; font-family: system-ui, Segoe UI, sans-serif; }
    .card { background: #fff; padding: 40px; border-radius: 14px; width: 360px; box-shadow: 0 20px 50px rgba(0,0,0,0.35); color: #2b1b2a; }
    .brand { color: #e07a5f; font-weight: 900; font-size: 1.8rem; letter-spacing: 2px; margin-bottom: 6px; }
    h2 { margin: 0 0 4px 0; font-size: 1.5rem; }
    .sub { color: #6b5b63; font-size: 0.9rem; margin-bottom: 24px; }
    .field { margin-bottom: 16px; }
    label { display: block; font-size: 0.85rem; margin-bottom: 6px; color: #6b5b63; font-weight: 600; }
    input { width: 100%; padding: 10px 12px; border: 1px solid #d8ced3; border-radius: 8px; font-size: 1rem; box-sizing: border-box; }
    input:focus { outline: none; border-color: #e07a5f; }
    .btn { width: 100%; padding: 10px; background: #e07a5f; border: none; color: #fff; border-radius: 8px; font-size: 1rem; font-weight: 700; cursor: pointer; }
    .btn:disabled { opacity: 0.6; cursor: not-allowed; }
    .btn:hover:not(:disabled) { background: #c95f3c; }
    .error { color: #b00020; margin-top: 10px; font-size: 0.85rem; }
    .hint { margin-top: 16px; font-size: 0.8rem; color: #6b5b63; text-align: center; }
  `],
})
export class LoginComponent {
  model = { username: '', password: '' };
  loading = false;
  error = '';

  constructor(private auth: AuthService, private router: Router) {}

  async onSubmit() {
    this.loading = true;
    this.error = '';
    const res = await this.auth.login(this.model.username, this.model.password);
    this.loading = false;
    if (res.ok) {
      await this.router.navigateByUrl('/today');
    } else {
      this.error = res.error ?? 'Login failed';
    }
  }
}
