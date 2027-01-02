import { Injectable, signal, inject } from '@angular/core';
import { TauriApiService } from './tauri-api.service';
import { ClockInfo, SidebarSummary, UserDto } from './models';

@Injectable({ providedIn: 'root' })
export class AppStateService {
  private readonly api = inject(TauriApiService);

  readonly user = signal<UserDto | null>(null);
  readonly needsBootstrap = signal<boolean>(false);
  readonly authLoaded = signal<boolean>(false);
  readonly sidebar = signal<SidebarSummary | null>(null);
  readonly clock = signal<ClockInfo | null>(null);
  readonly logoDataUrl = signal<string | null>(null);

  async refreshAuth(): Promise<void> {
    if (!this.api.isTauri) {
      this.authLoaded.set(true);
      this.needsBootstrap.set(true);
      return;
    }
    try {
      const status = await this.api.authStatus();
      this.needsBootstrap.set(status.needs_bootstrap);
      this.user.set(status.user);
      if (status.user) {
        await this.refreshShell();
      }
    } finally {
      this.authLoaded.set(true);
    }
  }

  async refreshShell(): Promise<void> {
    if (!this.api.isTauri) return;
    const [sidebar, clock, logo] = await Promise.all([
      this.api.sidebarBadgesGet().catch(() => null),
      this.api.clockGet().catch(() => null),
      this.api.schoolLogoGetDataUrl().catch(() => null),
    ]);
    if (sidebar) this.sidebar.set(sidebar);
    if (clock) this.clock.set(clock);
    this.logoDataUrl.set(logo);
  }

  setSession(user: UserDto | null): void {
    this.user.set(user);
    if (user) {
      this.needsBootstrap.set(false);
    }
  }

  async logout(): Promise<void> {
    if (this.api.isTauri) {
      await this.api.authLogout();
    }
    this.user.set(null);
  }
}
