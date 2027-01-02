import { Component, computed, inject } from '@angular/core';
import { Router, RouterLink, RouterLinkActive, RouterOutlet } from '@angular/router';
import { AppStateService } from '../core/app-state.service';
import { Role } from '../core/models';

interface NavItem {
  key: string;
  label: string;
  route: string;
  phase?: number;
  roles: Role[];
}

@Component({
  selector: 'app-shell',
  standalone: true,
  imports: [RouterOutlet, RouterLink, RouterLinkActive],
  template: `
    <div class="shell">
      <aside class="sidebar" aria-label="Primary navigation">
        <div class="brand">
          @if (state.logoDataUrl(); as logo) {
            <img [src]="logo" alt="School logo" class="brand-logo" />
          } @else {
            <div class="brand-mark" aria-hidden="true">S</div>
          }
          <div class="brand-text">
            <span class="brand-name">Skulli</span>
            <span class="brand-sub">School Management</span>
          </div>
        </div>

        <nav class="nav-list">
          @for (item of visibleNav(); track item.key) {
            @if (item.phase) {
              <div class="nav-item nav-disabled" [title]="'Scheduled for Phase ' + item.phase">
                <div class="nav-title-row">
                  <span class="nav-label">{{ item.label }}</span>
                  <span class="phase-pill">P{{ item.phase }}</span>
                </div>
                <span class="nav-sub">{{ badgeFor(item.key)?.subtitle || 'Phase ' + item.phase }}</span>
              </div>
            } @else {
              <a
                class="nav-item"
                [routerLink]="item.route"
                routerLinkActive="active"
              >
                <div class="nav-title-row">
                  <span class="nav-label">{{ item.label }}</span>
                  @if (badgeFor(item.key)?.alert) {
                    <span class="alert-dot" aria-label="Needs attention">!</span>
                  }
                </div>
                <span class="nav-sub">{{ badgeFor(item.key)?.subtitle || '' }}</span>
              </a>
            }
          }
        </nav>

        <footer class="sidebar-foot">
          <div class="foot-school">{{ state.sidebar()?.school_name || 'Skulli' }}</div>
          <div class="foot-contact">{{ state.sidebar()?.school_contact || '' }}</div>
        </footer>
      </aside>

      <div class="main-area">
        <header class="topbar">
          <div class="topbar-left">
            <span class="topbar-school">{{ state.sidebar()?.school_name || 'Skulli' }}</span>
            @if (state.sidebar()?.term_name) {
              <span class="sep" aria-hidden="true">·</span>
              <span>{{ state.sidebar()?.term_name }}</span>
              @if (state.sidebar()?.week_number) {
                <span class="sep" aria-hidden="true">·</span>
                <span>week {{ state.sidebar()?.week_number }} of {{ state.sidebar()?.total_weeks }}</span>
              }
            }
            @if (state.clock()?.today) {
              <span class="sep" aria-hidden="true">·</span>
              <span>{{ state.clock()?.today }}</span>
            }
          </div>

          <div class="topbar-right">
            @if (state.sidebar()?.demo_mode) {
              <a routerLink="/import" class="sample-pill" title="Manage or clear sample data">
                SAMPLE DATA
              </a>
            }
            @if (state.user(); as user) {
              <span class="user-chip">
                <strong>{{ user.display_name }}</strong>
                <span class="role-tag">{{ user.role }}</span>
              </span>
              <button type="button" class="btn btn-secondary btn-sm" (click)="signOut()">
                Sign out
              </button>
            }
          </div>
        </header>

        <main class="content">
          <router-outlet />
        </main>
      </div>
    </div>
  `,
  styles: `
    .shell {
      display: grid;
      grid-template-columns: 232px 1fr;
      min-height: 100vh;
    }

    .sidebar {
      background: linear-gradient(180deg, var(--plum-900) 0%, var(--plum-950) 100%);
      color: #ffffff;
      display: flex;
      flex-direction: column;
      padding: 0.9rem 0.65rem;
      gap: 0.75rem;
      position: sticky;
      top: 0;
      height: 100vh;
      overflow-y: auto;
    }

    .brand {
      display: flex;
      align-items: center;
      gap: 0.65rem;
      padding: 0.35rem 0.5rem 0.6rem;
      border-bottom: 1px solid rgba(255, 255, 255, 0.12);
    }

    .brand-mark {
      width: 36px;
      height: 36px;
      border-radius: 10px;
      background: var(--copper-500);
      color: #fff;
      font-weight: 800;
      font-size: 1.15rem;
      display: grid;
      place-items: center;
      flex-shrink: 0;
    }

    .brand-logo {
      width: 36px;
      height: 36px;
      object-fit: contain;
      border-radius: 8px;
      background: rgba(255, 255, 255, 0.92);
      padding: 2px;
      flex-shrink: 0;
    }

    .brand-text {
      display: flex;
      flex-direction: column;
      line-height: 1.15;
    }

    .brand-name {
      font-weight: 800;
      font-size: 1.05rem;
      letter-spacing: 0.02em;
    }

    .brand-sub {
      font-size: 0.72rem;
      color: var(--copper-300);
    }

    .nav-list {
      display: flex;
      flex-direction: column;
      gap: 0.2rem;
      flex: 1;
    }

    .nav-item {
      display: flex;
      flex-direction: column;
      padding: 0.45rem 0.65rem;
      border-radius: var(--radius-sm);
      text-decoration: none;
      color: #f2ecf6;
      transition: background-color 120ms ease;
    }

    a.nav-item:hover {
      background: rgba(255, 255, 255, 0.1);
    }

    a.nav-item.active {
      background: #ffffff;
      color: var(--plum-900);
    }

    a.nav-item.active .nav-sub {
      color: var(--ink-500);
    }

    .nav-disabled {
      opacity: 0.56;
      cursor: default;
    }

    .nav-title-row {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 0.4rem;
    }

    .nav-label {
      font-weight: 700;
      font-size: 0.88rem;
    }

    .nav-sub {
      font-size: 0.73rem;
      color: #bbb5c2;
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }

    .alert-dot {
      width: 18px;
      height: 18px;
      border-radius: 999px;
      background: var(--copper-500);
      color: #fff;
      font-size: 0.7rem;
      font-weight: 800;
      display: grid;
      place-items: center;
      flex-shrink: 0;
    }

    .phase-pill {
      font-size: 0.65rem;
      font-weight: 700;
      padding: 0.05rem 0.35rem;
      border-radius: 999px;
      background: rgba(255, 255, 255, 0.14);
      color: #dfd6e6;
    }

    .sidebar-foot {
      border-top: 1px solid rgba(255, 255, 255, 0.12);
      padding: 0.65rem 0.5rem 0.2rem;
      font-size: 0.74rem;
      color: #c8bfd0;
    }

    .foot-school {
      font-weight: 700;
      color: #ffffff;
    }

    .main-area {
      display: flex;
      flex-direction: column;
      min-width: 0;
    }

    .topbar {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 1rem;
      padding: 0.65rem 1.25rem;
      background: var(--plum-900);
      color: #f3edf7;
      font-size: 0.84rem;
      position: sticky;
      top: 0;
      z-index: 10;
    }

    .topbar-left,
    .topbar-right {
      display: flex;
      align-items: center;
      gap: 0.55rem;
      flex-wrap: wrap;
    }

    .topbar-school {
      font-weight: 700;
      color: var(--copper-300);
    }

    .sep {
      color: rgba(255, 255, 255, 0.35);
    }

    .sample-pill {
      background: var(--copper-500);
      color: #fff;
      font-size: 0.72rem;
      font-weight: 800;
      letter-spacing: 0.06em;
      padding: 0.2rem 0.6rem;
      border-radius: 999px;
      text-decoration: none;
    }

    .user-chip {
      display: inline-flex;
      align-items: center;
      gap: 0.4rem;
      background: rgba(255, 255, 255, 0.1);
      padding: 0.2rem 0.55rem;
      border-radius: 999px;
      font-size: 0.8rem;
    }

    .role-tag {
      text-transform: uppercase;
      font-size: 0.66rem;
      font-weight: 700;
      color: var(--copper-300);
    }

    .content {
      padding: 1.25rem;
      max-width: 1400px;
      width: 100%;
    }
  `,
})
export class AppShellComponent {
  readonly state = inject(AppStateService);
  private readonly router = inject(Router);

  private readonly navItems: NavItem[] = [
    { key: 'today', label: 'Today', route: '/today', roles: ['admin', 'office', 'teacher'] },
    { key: 'learners', label: 'Learners', route: '/learners', roles: ['admin', 'office', 'teacher'] },
    { key: 'classes', label: 'Classes', route: '/classes', roles: ['admin', 'office', 'teacher'] },
    { key: 'teachers', label: 'Teachers', route: '/teachers', roles: ['admin', 'office'] },
    { key: 'attendance', label: 'Attendance', route: '/attendance', roles: ['admin', 'office', 'teacher'] },
    { key: 'gradebook', label: 'Gradebook', route: '/gradebook', roles: ['admin', 'office', 'teacher'] },
    { key: 'reports', label: 'Report Cards', route: '/reports', roles: ['admin', 'office', 'teacher'] },
    { key: 'dashboard', label: 'Dashboard', route: '/dashboard', roles: ['admin', 'office', 'teacher'] },
    { key: 'fees', label: 'Fees & Receipts', route: '/fees', roles: ['admin', 'office'] },
    { key: 'communications', label: 'Communications', route: '/communications', roles: ['admin', 'office'] },
    { key: 'calendar', label: 'School Calendar', route: '/calendar', roles: ['admin', 'office', 'teacher'] },
    { key: 'settings', label: 'Settings', route: '/settings', roles: ['admin'] },
    { key: 'operations', label: 'Operations & Cron', route: '/operations', roles: ['admin'] },
    { key: 'import', label: 'Import & Demo Data', route: '/import', roles: ['admin'] },
  ];

  readonly visibleNav = computed(() => {
    const role = this.state.user()?.role ?? 'admin';
    return this.navItems.filter((item) => item.roles.includes(role));
  });

  badgeFor(key: string) {
    return this.state.sidebar()?.badges.find((b) => b.key === key);
  }

  async signOut(): Promise<void> {
    await this.state.logout();
    await this.router.navigateByUrl('/login');
  }
}
