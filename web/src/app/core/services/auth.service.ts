import {Injectable, signal, WritableSignal} from '@angular/core';
import {Router} from '@angular/router';
import {LoginResponse, UserDto} from '../models';
import {ApiService} from './api.service';

@Injectable({ providedIn: 'root' })
export class AuthService {
  private userSignal: WritableSignal<UserDto | null> = signal(null);
  readonly user = this.userSignal.asReadonly();

  constructor(private api: ApiService, private router: Router) {}

  get isLoggedIn() { return this.userSignal() !== null; }
  get isAdmin() { return this.userSignal()?.role === 'Admin'; }

  async login(username: string, password: string): Promise<LoginResponse> {
    const res = await this.api.login({ username, password });
    if (res.ok && res.user) {
      this.userSignal.set(res.user);
    }
    return res;
  }

  async init(): Promise<boolean> {
    try {
      const u = await this.api.me();
      this.userSignal.set(u);
      return true;
    } catch {
      this.userSignal.set(null);
      return false;
    }
  }

  async logout(): Promise<void> {
    await this.api.logout().catch(() => {});
    this.userSignal.set(null);
    this.router.navigate(['/login']);
  }
}
