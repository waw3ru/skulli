import {Component, OnInit} from '@angular/core';
import {Router, RouterLink, RouterLinkActive, RouterOutlet} from '@angular/router';
import {AuthService} from './core/services/auth.service';
import {ApiService} from './core/services/api.service';

@Component({
  selector: 'app-root',
  standalone: true,
  imports: [RouterOutlet, RouterLink, RouterLinkActive],
  templateUrl: './app.component.html',
  styleUrl: './app.component.scss',
})
export class AppComponent implements OnInit {
  today = '';
  term = '';
  demo = false;

  navItems = [
    { path: '/today', label: 'Today', icon: '☀' },
    { path: '/dashboard', label: 'Dashboard', icon: '📊' },
    { path: '/learners', label: 'Learners', icon: '👥' },
    { path: '/classes', label: 'Classes', icon: '🏫' },
    { path: '/teachers', label: 'Teachers', icon: '🧑‍🏫' },
    { path: '/attendance', label: 'Attendance', icon: '📋' },
    { path: '/gradebook', label: 'Gradebook', icon: '📘' },
    { path: '/report-cards', label: 'Report Cards', icon: '📄' },
    { path: '/fees-receipts', label: 'Fees & Receipts', icon: '💳' },
    { path: '/calendar', label: 'Calendar', icon: '📅' },
    { path: '/communications', label: 'Communications', icon: '✉️' },
    { path: '/audit-log', label: 'Audit Log', icon: '📜' },
    { path: '/backup-restore', label: 'Backup & Restore', icon: '💾' },
    { path: '/year-end', label: 'Year-End', icon: '🔄' },
    { path: '/settings', label: 'Settings', icon: '⚙️' },
    { path: '/import', label: 'Import', icon: '📥' },
  ];

  constructor(public auth: AuthService, private router: Router, private api: ApiService) {
    void this.auth.init().then((ok) => {
      if (!ok) this.router.navigateByUrl('/login');
    });
  }

  async ngOnInit() {
    try {
      const t = await this.api.getToday();
      this.today = t.today;
    } catch {}
    try {
      const s = await this.api.listSettings();
      const termS = s.settings.find((x) => x.key === 'current_term');
      const demoS = s.settings.find((x) => x.key === 'demo_mode');
      this.term = termS?.value ?? '';
      this.demo = demoS?.value === 'Yes';
    } catch {}
  }
}
