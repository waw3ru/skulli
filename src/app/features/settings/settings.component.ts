import { Component, OnInit, computed, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { AppStateService } from '../../core/app-state.service';
import { TauriApiService, extractError } from '../../core/tauri-api.service';
import { AdminLists, CommsConfigSummary, MpesaConfig, Role, UserDto } from '../../core/models';

type SettingsTab = 'general' | 'kenya' | 'messaging' | 'fees' | 'academics' | 'lists' | 'users';

@Component({
  selector: 'app-settings',
  standalone: true,
  imports: [FormsModule],
  template: `
    <div class="page">
      <div class="page-head">
        <div>
          <h1>Settings & Admin Lists</h1>
          <p class="subtitle">School details, currency, rules, grading scale, fee lists, and user accounts.</p>
        </div>
      </div>

      @if (error()) {
        <div class="banner banner-error" role="alert">{{ error() }}</div>
      }
      @if (notice()) {
        <div class="banner banner-success" role="status">{{ notice() }}</div>
      }

      <div class="tabs" role="tablist" aria-label="Settings sections">
        <button type="button" role="tab" [attr.aria-selected]="tab() === 'general'" [class.active]="tab() === 'general'" (click)="tab.set('general')">
          School & General
        </button>
        <button type="button" role="tab" [attr.aria-selected]="tab() === 'kenya'" [class.active]="tab() === 'kenya'" (click)="tab.set('kenya')">
          Kenya & M-Pesa
        </button>
        <button type="button" role="tab" [attr.aria-selected]="tab() === 'messaging'" [class.active]="tab() === 'messaging'" (click)="tab.set('messaging')">
          Messaging (SMTP/WA/SMS)
        </button>
        <button type="button" role="tab" [attr.aria-selected]="tab() === 'fees'" [class.active]="tab() === 'fees'" (click)="tab.set('fees')">
          Grades & Fees
        </button>
        <button type="button" role="tab" [attr.aria-selected]="tab() === 'academics'" [class.active]="tab() === 'academics'" (click)="tab.set('academics')">
          Academics
        </button>
        <button type="button" role="tab" [attr.aria-selected]="tab() === 'lists'" [class.active]="tab() === 'lists'" (click)="tab.set('lists')">
          Lists
        </button>
        <button type="button" role="tab" [attr.aria-selected]="tab() === 'users'" [class.active]="tab() === 'users'" (click)="tab.set('users')">
          Users & Roles
        </button>
      </div>

      @if (loading()) {
        <div class="card">Loading settings…</div>
      } @else {
        @switch (tab()) {
          @case ('general') {
            <form class="card grid-form" (ngSubmit)="saveGeneralSettings()">
              <div class="field">
                <label for="s-name">School Name</label>
                <input id="s-name" name="school_name" [(ngModel)]="settings['school_name']" required />
              </div>
              <div class="field">
                <label for="s-principal">Principal</label>
                <input id="s-principal" name="principal_name" [(ngModel)]="settings['principal_name']" />
              </div>
              <div class="field span-2">
                <label for="s-addr">School Address</label>
                <input id="s-addr" name="school_address" [(ngModel)]="settings['school_address']" />
              </div>
              <div class="field span-2">
                <label for="s-contact">School Contact</label>
                <input id="s-contact" name="school_contact" [(ngModel)]="settings['school_contact']" />
              </div>

              <div class="field">
                <label for="s-cur">Currency Symbol</label>
                <input id="s-cur" name="currency_symbol" [(ngModel)]="settings['currency_symbol']" maxlength="5" />
              </div>
              <div class="field">
                <label for="s-dec">Currency Decimals</label>
                <input id="s-dec" name="currency_decimals" type="number" min="0" max="4" [(ngModel)]="settings['currency_decimals']" />
              </div>

              <div class="field">
                <label for="s-att">At Risk If Attendance Under (0–1)</label>
                <input id="s-att" name="risk_attendance" type="number" step="0.01" min="0" max="1" [(ngModel)]="settings['risk_attendance']" />
                <span class="hint">Example: 0.90 = 90%</span>
              </div>
              <div class="field">
                <label for="s-drop">At Risk If Average Drops By</label>
                <input id="s-drop" name="risk_drop" type="number" step="0.5" min="0" max="100" [(ngModel)]="settings['risk_drop']" />
              </div>

              <div class="field toggle-field">
                <label class="checkbox-inline">
                  <input type="checkbox" name="use_fees" [checked]="settings['use_fees'] !== 'false'" (change)="settings['use_fees'] = $any($event.target).checked ? 'true' : 'false'" />
                  Use Fees
                </label>
              </div>
              <div class="field toggle-field">
                <label class="checkbox-inline">
                  <input type="checkbox" name="late_counts_present" [checked]="settings['late_counts_present'] !== 'false'" (change)="settings['late_counts_present'] = $any($event.target).checked ? 'true' : 'false'" />
                  Count Late As Present
                </label>
              </div>

              <div class="field">
                <label for="s-docs">Documents Folder</label>
                <input id="s-docs" name="documents_folder" [(ngModel)]="settings['documents_folder']" />
              </div>
              <div class="field">
                <label for="s-pics">Pictures Folder</label>
                <div class="inline-row">
                  <input id="s-pics" name="pictures_folder" [(ngModel)]="settings['pictures_folder']" />
                  <button type="button" class="btn btn-secondary btn-sm" (click)="choosePicturesFolder()">Browse…</button>
                </div>
              </div>

              <div class="field span-2">
                <label>School Logo</label>
                <div class="inline-row">
                  @if (state.logoDataUrl(); as logo) {
                    <img [src]="logo" alt="Current school logo" class="logo-preview" />
                  }
                  <button type="button" class="btn btn-secondary btn-sm" (click)="chooseLogo()">Choose Logo Image…</button>
                </div>
              </div>

              @if (settings['demo_mode'] === 'true') {
                <div class="field span-2 demo-box">
                  <label for="s-demo-today">Demo Mode Simulated "Today" (ISO YYYY-MM-DD)</label>
                  <div class="inline-row">
                    <input id="s-demo-today" name="demo_today" type="date" [(ngModel)]="demoDate" />
                    <button type="button" class="btn btn-secondary btn-sm" (click)="applyDemoClock()">Apply Date</button>
                  </div>
                </div>
              }

              <div class="actions span-2">
                <button type="submit" class="btn btn-primary" [disabled]="saving()">
                  {{ saving() ? 'Saving…' : 'Save Settings' }}
                </button>
              </div>
            </form>
          }

          @case ('kenya') {
            <div class="stack">
              <form class="card grid-form" (ngSubmit)="saveGeneralSettings()">
                <div class="span-2">
                  <h2>Kenya Context & M-Pesa Daraja</h2>
                  <p class="subtitle">Defaults to <code>KES</code> and <code>Africa/Nairobi</code> (EAT, UTC+03:00). M-Pesa API keys are optional and stored only in your OS keyring — Skulli works fully offline without them.</p>
                </div>

                <div class="field">
                  <label for="k-tz">Timezone</label>
                  <input id="k-tz" name="timezone" [(ngModel)]="settings['timezone']" placeholder="Africa/Nairobi" />
                </div>
                <div class="field">
                  <label for="k-cur">Currency Symbol</label>
                  <input id="k-cur" name="k_currency_symbol" [(ngModel)]="settings['currency_symbol']" placeholder="KES " maxlength="6" />
                </div>

                <div class="field toggle-field span-2">
                  <label class="checkbox-inline">
                    <input type="checkbox" name="mpesa_enabled" [checked]="settings['mpesa_enabled'] === 'true'" (change)="settings['mpesa_enabled'] = $any($event.target).checked ? 'true' : 'false'" />
                    Enable Safaricom M-Pesa Daraja STK Push
                  </label>
                </div>

                <div class="field">
                  <label for="m-env">Environment</label>
                  <select id="m-env" name="mpesa_env" [(ngModel)]="settings['mpesa_env']">
                    <option value="sandbox">Sandbox (testing)</option>
                    <option value="production">Production (live)</option>
                  </select>
                </div>
                <div class="field">
                  <label for="m-short">PayBill / Till Shortcode</label>
                  <input id="m-short" name="mpesa_shortcode" [(ngModel)]="settings['mpesa_shortcode']" placeholder="e.g. 174379" />
                </div>

                <div class="field">
                  <label for="m-prefix">Account Reference Prefix</label>
                  <input id="m-prefix" name="mpesa_account_ref_prefix" [(ngModel)]="settings['mpesa_account_ref_prefix']" placeholder="SKULLI" />
                </div>
                <div class="field">
                  <label for="m-cb">Callback URL (optional)</label>
                  <input id="m-cb" name="mpesa_callback_url" [(ngModel)]="settings['mpesa_callback_url']" placeholder="https://..." />
                </div>

                <div class="actions span-2">
                  <button type="submit" class="btn btn-primary" [disabled]="saving()">
                    {{ saving() ? 'Saving…' : 'Save M-Pesa Settings' }}
                  </button>
                </div>
              </form>

              <form class="card grid-form" (ngSubmit)="saveMpesaSecrets()">
                <div class="span-2 inline-row" style="justify-content: space-between; align-items: center;">
                  <div>
                    <h2 style="margin-bottom: 0.2rem;">Daraja API Credentials (OS Keyring)</h2>
                    <p class="subtitle">Never saved to SQLite or backups.</p>
                  </div>
                  <span class="badge" [class.badge-green]="mpesaConfig()?.has_credentials" [class.badge-muted]="!mpesaConfig()?.has_credentials">
                    {{ mpesaConfig()?.has_credentials ? 'Keys stored in keyring' : 'Not configured (offline mode)' }}
                  </span>
                </div>

                <div class="field span-2">
                  <label for="ms-ck">Consumer Key</label>
                  <input id="ms-ck" name="consumer_key" type="password" [(ngModel)]="mpesaSecrets.consumerKey" autocomplete="off" required />
                </div>
                <div class="field">
                  <label for="ms-cs">Consumer Secret</label>
                  <input id="ms-cs" name="consumer_secret" type="password" [(ngModel)]="mpesaSecrets.consumerSecret" autocomplete="off" required />
                </div>
                <div class="field">
                  <label for="ms-pk">Lipa na M-Pesa Passkey</label>
                  <input id="ms-pk" name="passkey" type="password" [(ngModel)]="mpesaSecrets.passkey" autocomplete="off" required />
                </div>

                <div class="actions span-2" style="gap: 0.5rem;">
                  @if (mpesaConfig()?.has_credentials) {
                    <button type="button" class="btn btn-secondary" (click)="clearMpesaSecrets()">Remove Keys</button>
                  }
                  <button type="submit" class="btn btn-primary">Save Keys to Keyring</button>
                </div>
              </form>
            </div>
          }

          @case ('messaging') {
            <div class="stack">
              <!-- SMTP -->
              <form class="card grid-form" (ngSubmit)="saveGeneralSettings()">
                <div class="span-2 inline-row" style="justify-content: space-between; align-items: center;">
                  <div>
                    <h2 style="margin-bottom: 0.15rem;">Email (SMTP)</h2>
                    <p class="subtitle">Password is stored only in your OS keyring.</p>
                  </div>
                  <span class="badge" [class.badge-green]="commsConfig()?.smtp?.has_password" [class.badge-muted]="!commsConfig()?.smtp?.has_password">
                    {{ commsConfig()?.smtp?.has_password ? 'Password stored' : 'Not configured' }}
                  </span>
                </div>
                <div class="field">
                  <label for="smtp-host">SMTP Host</label>
                  <input id="smtp-host" name="smtp_host" [(ngModel)]="settings['smtp_host']" placeholder="smtp.gmail.com" />
                </div>
                <div class="field">
                  <label for="smtp-port">Port</label>
                  <input id="smtp-port" name="smtp_port" type="number" [(ngModel)]="settings['smtp_port']" placeholder="587" />
                </div>
                <div class="field">
                  <label for="smtp-user">Username</label>
                  <input id="smtp-user" name="smtp_username" [(ngModel)]="settings['smtp_username']" />
                </div>
                <div class="field">
                  <label for="smtp-from">From Address</label>
                  <input id="smtp-from" name="smtp_from" [(ngModel)]="settings['smtp_from']" placeholder="office@school.ac.ke" />
                </div>
                <div class="field">
                  <label for="smtp-pwd">SMTP Password (Keyring)</label>
                  <div class="inline-row">
                    <input id="smtp-pwd" name="smtp_pwd" type="password" [(ngModel)]="commsSecrets.smtp" autocomplete="off" />
                    <button type="button" class="btn btn-secondary btn-sm" (click)="saveCommsSecret('smtp')">Save Key</button>
                    @if (commsConfig()?.smtp?.has_password) {
                      <button type="button" class="btn btn-secondary btn-sm" (click)="clearCommsSecret('smtp')">Clear</button>
                    }
                  </div>
                </div>
                <div class="actions">
                  <button type="submit" class="btn btn-primary btn-sm">Save SMTP Settings</button>
                </div>
              </form>

              <!-- WhatsApp Cloud API -->
              <form class="card grid-form" (ngSubmit)="saveGeneralSettings()">
                <div class="span-2 inline-row" style="justify-content: space-between; align-items: center;">
                  <div>
                    <h2 style="margin-bottom: 0.15rem;">WhatsApp Cloud API</h2>
                    <p class="subtitle">Meta Graph API access token is stored only in your OS keyring.</p>
                  </div>
                  <span class="badge" [class.badge-green]="commsConfig()?.whatsapp?.has_token" [class.badge-muted]="!commsConfig()?.whatsapp?.has_token">
                    {{ commsConfig()?.whatsapp?.has_token ? 'Token stored' : 'Not configured' }}
                  </span>
                </div>
                <div class="field toggle-field span-2">
                  <label class="checkbox-inline">
                    <input type="checkbox" name="wa_enabled" [checked]="settings['whatsapp_enabled'] === 'true'" (change)="settings['whatsapp_enabled'] = $any($event.target).checked ? 'true' : 'false'" />
                    Enable WhatsApp Cloud API
                  </label>
                </div>
                <div class="field">
                  <label for="wa-pid">Phone Number ID</label>
                  <input id="wa-pid" name="whatsapp_phone_number_id" [(ngModel)]="settings['whatsapp_phone_number_id']" />
                </div>
                <div class="field">
                  <label for="wa-ver">API Version</label>
                  <input id="wa-ver" name="whatsapp_api_version" [(ngModel)]="settings['whatsapp_api_version']" placeholder="v21.0" />
                </div>
                <div class="field">
                  <label for="wa-tok">Access Token (Keyring)</label>
                  <div class="inline-row">
                    <input id="wa-tok" name="wa_tok" type="password" [(ngModel)]="commsSecrets.whatsapp" autocomplete="off" />
                    <button type="button" class="btn btn-secondary btn-sm" (click)="saveCommsSecret('whatsapp')">Save Key</button>
                    @if (commsConfig()?.whatsapp?.has_token) {
                      <button type="button" class="btn btn-secondary btn-sm" (click)="clearCommsSecret('whatsapp')">Clear</button>
                    }
                  </div>
                </div>
                <div class="actions">
                  <button type="submit" class="btn btn-primary btn-sm">Save WhatsApp Settings</button>
                </div>
              </form>

              <!-- SMS (Africa's Talking) -->
              <form class="card grid-form" (ngSubmit)="saveGeneralSettings()">
                <div class="span-2 inline-row" style="justify-content: space-between; align-items: center;">
                  <div>
                    <h2 style="margin-bottom: 0.15rem;">SMS Gateway (Africa's Talking)</h2>
                    <p class="subtitle">API key is stored only in your OS keyring. Kenyan numbers normalize to +254…</p>
                  </div>
                  <span class="badge" [class.badge-green]="commsConfig()?.sms?.has_api_key" [class.badge-muted]="!commsConfig()?.sms?.has_api_key">
                    {{ commsConfig()?.sms?.has_api_key ? 'API key stored' : 'Not configured' }}
                  </span>
                </div>
                <div class="field toggle-field span-2">
                  <label class="checkbox-inline">
                    <input type="checkbox" name="sms_enabled" [checked]="settings['sms_enabled'] === 'true'" (change)="settings['sms_enabled'] = $any($event.target).checked ? 'true' : 'false'" />
                    Enable SMS Gateway
                  </label>
                </div>
                <div class="field">
                  <label for="sms-env">Environment</label>
                  <select id="sms-env" name="sms_env" [(ngModel)]="settings['sms_env']">
                    <option value="sandbox">Sandbox</option>
                    <option value="production">Production</option>
                  </select>
                </div>
                <div class="field">
                  <label for="sms-user">Username</label>
                  <input id="sms-user" name="sms_username" [(ngModel)]="settings['sms_username']" placeholder="sandbox" />
                </div>
                <div class="field">
                  <label for="sms-sid">Sender ID (optional)</label>
                  <input id="sms-sid" name="sms_sender_id" [(ngModel)]="settings['sms_sender_id']" placeholder="SKULLI" />
                </div>
                <div class="field">
                  <label for="sms-key">SMS API Key (Keyring)</label>
                  <div class="inline-row">
                    <input id="sms-key" name="sms_key" type="password" [(ngModel)]="commsSecrets.sms" autocomplete="off" />
                    <button type="button" class="btn btn-secondary btn-sm" (click)="saveCommsSecret('sms')">Save Key</button>
                    @if (commsConfig()?.sms?.has_api_key) {
                      <button type="button" class="btn btn-secondary btn-sm" (click)="clearCommsSecret('sms')">Clear</button>
                    }
                  </div>
                </div>
                <div class="actions span-2">
                  <button type="submit" class="btn btn-primary btn-sm">Save SMS Settings</button>
                </div>
              </form>
            </div>
          }

          @case ('fees') {
            <div class="stack">
              <section class="card">
                <h2>Grades & Term Fees ({{ lists()?.academic_year_name || 'No academic year' }})</h2>
                @if (lists()?.grades?.length) {
                  <div class="table-wrapper" tabindex="0" role="region" aria-label="Grades and fees">
                    <table class="data-table">
                      <thead>
                        <tr>
                          <th>Grade</th>
                          <th>Fee Breakdown</th>
                          <th class="num">Total / Term</th>
                        </tr>
                      </thead>
                      <tbody>
                        @for (g of lists()!.grades; track g.id) {
                          <tr>
                            <th>{{ g.name }}</th>
                            <td>
                              @for (f of g.fees; track f.id) {
                                <span class="badge badge-plum fee-chip">{{ f.label }}: {{ formatMoney(f.amount_minor) }}</span>
                              }
                            </td>
                            <td class="num"><strong>{{ formatMoney(sumFees(g.fees)) }}</strong></td>
                          </tr>
                        }
                      </tbody>
                    </table>
                  </div>
                } @else {
                  <p class="hint">No grades yet. Import a workbook or add a grade below.</p>
                }
              </section>

              <section class="card">
                <h2>Optional Fees</h2>
                @if (lists()?.optional_fees?.length) {
                  <div class="table-wrapper" tabindex="0" role="region" aria-label="Optional fees">
                    <table class="data-table">
                      <thead>
                        <tr>
                          <th>Name</th>
                          <th class="num">Amount / Term</th>
                          <th>Status</th>
                        </tr>
                      </thead>
                      <tbody>
                        @for (f of lists()!.optional_fees; track f.id) {
                          <tr>
                            <th>{{ f.name }}</th>
                            <td class="num">{{ formatMoney(f.amount_minor) }}</td>
                            <td>
                              <span class="badge" [class.badge-green]="f.active" [class.badge-muted]="!f.active">
                                {{ f.active ? 'Active' : 'Inactive' }}
                              </span>
                            </td>
                          </tr>
                        }
                      </tbody>
                    </table>
                  </div>
                } @else {
                  <p class="hint">No optional fees configured.</p>
                }
              </section>
            </div>
          }

          @case ('academics') {
            <div class="two-col">
              <section class="card">
                <div class="section-head">
                  <h2>Default Assessments</h2>
                  @if (assessmentWeightSum() !== 100) {
                    <span class="badge badge-copper">Total: {{ assessmentWeightSum() }}% (should be 100%)</span>
                  } @else {
                    <span class="badge badge-green">Total: 100%</span>
                  }
                </div>
                <div class="table-wrapper" tabindex="0" role="region" aria-label="Default assessments">
                  <table class="data-table">
                    <thead>
                      <tr><th>Name</th><th class="num">Weight %</th></tr>
                    </thead>
                    <tbody>
                      @for (a of lists()?.assessment_types || []; track a.id) {
                        <tr>
                          <th>{{ a.name }}</th>
                          <td class="num">{{ a.default_weight }}</td>
                        </tr>
                      }
                    </tbody>
                  </table>
                </div>
              </section>

              <section class="card">
                <h2>Grading Scale</h2>
                <div class="table-wrapper" tabindex="0" role="region" aria-label="Grading scale">
                  <table class="data-table">
                    <thead>
                      <tr><th>Band</th><th class="num">From</th><th>Meaning</th></tr>
                    </thead>
                    <tbody>
                      @for (b of lists()?.grade_bands || []; track b.id) {
                        <tr>
                          <th><span class="badge badge-plum">{{ b.letter }}</span></th>
                          <td class="num">{{ b.min_mark }}</td>
                          <td>{{ b.meaning }}</td>
                        </tr>
                      }
                    </tbody>
                  </table>
                </div>
              </section>

              <section class="card span-2">
                <h2>Subjects</h2>
                <div class="chip-grid">
                  @for (s of lists()?.subjects || []; track s.id) {
                    <span class="badge badge-plum">{{ s.name }}</span>
                  }
                </div>
              </section>
            </div>
          }

          @case ('lists') {
            <div class="two-col">
              <section class="card">
                <h2>Payment Methods</h2>
                <div class="chip-grid">
                  @for (m of lists()?.pay_methods || []; track m.id) {
                    <span class="badge badge-plum">{{ m.name }}</span>
                  }
                </div>
              </section>
              @for (cat of lookupCategories; track cat.key) {
                <section class="card">
                  <h2>{{ cat.label }}</h2>
                  <div class="chip-grid">
                    @for (item of lookupItems(cat.key); track item.id) {
                      <span class="badge badge-muted">{{ item.value }}</span>
                    }
                  </div>
                </section>
              }
            </div>
          }

          @case ('users') {
            <div class="stack">
              <section class="card">
                <h2>Add / Edit User</h2>
                <form class="grid-form" (ngSubmit)="saveUser()">
                  <div class="field">
                    <label for="u-user">Username</label>
                    <input id="u-user" name="u_username" [(ngModel)]="userForm.username" required />
                  </div>
                  <div class="field">
                    <label for="u-disp">Display Name</label>
                    <input id="u-disp" name="u_display" [(ngModel)]="userForm.display_name" required />
                  </div>
                  <div class="field">
                    <label for="u-role">Role</label>
                    <select id="u-role" name="u_role" [(ngModel)]="userForm.role">
                      <option value="admin">Admin</option>
                      <option value="office">Office / Bursar</option>
                      <option value="teacher">Teacher (own classes)</option>
                    </select>
                  </div>
                  <div class="field">
                    <label for="u-pass">Password (min 8 chars)</label>
                    <input id="u-pass" name="u_password" type="password" [(ngModel)]="userForm.password" required minlength="8" />
                  </div>
                  <div class="actions span-2">
                    <button type="submit" class="btn btn-primary btn-sm">Add User</button>
                  </div>
                </form>
              </section>

              <section class="card">
                <h2>Existing Users</h2>
                <div class="table-wrapper" tabindex="0" role="region" aria-label="Users list">
                  <table class="data-table">
                    <thead>
                      <tr><th>Username</th><th>Name</th><th>Role</th><th>Status</th><th></th></tr>
                    </thead>
                    <tbody>
                      @for (u of users(); track u.id) {
                        <tr>
                          <th>{{ u.username }}</th>
                          <td>{{ u.display_name }}</td>
                          <td><span class="badge badge-plum">{{ u.role }}</span></td>
                          <td>
                            <span class="badge" [class.badge-green]="u.active" [class.badge-red]="!u.active">
                              {{ u.active ? 'Active' : 'Inactive' }}
                            </span>
                          </td>
                          <td class="num">
                            @if (u.id !== state.user()?.id) {
                              <button type="button" class="btn btn-secondary btn-sm" (click)="toggleUserActive(u)">
                                {{ u.active ? 'Deactivate' : 'Activate' }}
                              </button>
                            }
                          </td>
                        </tr>
                      }
                    </tbody>
                  </table>
                </div>
              </section>
            </div>
          }
        }
      }
    </div>
  `,
  styles: `
    .page {
      display: flex;
      flex-direction: column;
      gap: 1rem;
    }

    h1 {
      margin: 0;
      font-size: 1.4rem;
      color: var(--plum-900);
    }

    h2 {
      margin: 0 0 0.75rem;
      font-size: 1.02rem;
      color: var(--plum-900);
    }

    .subtitle {
      margin: 0.15rem 0 0;
      color: var(--ink-500);
      font-size: 0.88rem;
    }

    .tabs {
      display: flex;
      gap: 0.35rem;
      border-bottom: 1px solid var(--border);
      padding-bottom: 0.45rem;
      flex-wrap: wrap;
    }

    .tabs button {
      background: transparent;
      border: 1px solid transparent;
      border-radius: var(--radius-sm);
      padding: 0.45rem 0.85rem;
      font-weight: 600;
      color: var(--ink-600);
      cursor: pointer;
    }

    .tabs button.active {
      background: var(--plum-800);
      color: #fff;
    }

    .grid-form {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 0.9rem 1.2rem;
    }

    .two-col {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 1rem;
    }

    .span-2 {
      grid-column: 1 / -1;
    }

    .stack {
      display: flex;
      flex-direction: column;
      gap: 1rem;
    }

    .section-head {
      display: flex;
      align-items: center;
      justify-content: space-between;
      margin-bottom: 0.75rem;
    }

    .section-head h2 {
      margin: 0;
    }

    .inline-row {
      display: flex;
      align-items: center;
      gap: 0.6rem;
    }

    .inline-row input {
      flex: 1;
    }

    .toggle-field {
      justify-content: center;
    }

    .checkbox-inline {
      display: inline-flex;
      align-items: center;
      gap: 0.5rem;
      font-weight: 600;
      cursor: pointer;
    }

    .logo-preview {
      height: 40px;
      width: auto;
      border: 1px solid var(--border);
      border-radius: 6px;
      padding: 2px;
      background: #fff;
    }

    .demo-box {
      background: var(--copper-100);
      border: 1px solid var(--copper-300);
      border-radius: var(--radius-sm);
      padding: 0.75rem;
    }

    .fee-chip {
      margin-right: 0.35rem;
      margin-bottom: 0.2rem;
    }

    .chip-grid {
      display: flex;
      flex-wrap: wrap;
      gap: 0.45rem;
    }

    .actions {
      display: flex;
      justify-content: flex-end;
      padding-top: 0.4rem;
    }
  `,
})
export class SettingsComponent implements OnInit {
  readonly state = inject(AppStateService);
  private readonly api = inject(TauriApiService);

  readonly tab = signal<SettingsTab>('general');
  readonly loading = signal(true);
  readonly saving = signal(false);
  readonly error = signal<string | null>(null);
  readonly notice = signal<string | null>(null);
  readonly lists = signal<AdminLists | null>(null);
  readonly users = signal<UserDto[]>([]);
  readonly mpesaConfig = signal<MpesaConfig | null>(null);
  readonly commsConfig = signal<CommsConfigSummary | null>(null);

  settings: Record<string, string> = {};
  demoDate = '';
  mpesaSecrets = { consumerKey: '', consumerSecret: '', passkey: '' };
  commsSecrets = { smtp: '', whatsapp: '', sms: '' };
  userForm: { username: string; display_name: string; role: Role; password: string } = {
    username: '',
    display_name: '',
    role: 'teacher',
    password: '',
  };

  readonly lookupCategories = [
    { key: 'relationship', label: 'Relationships' },
    { key: 'gender', label: 'Genders' },
    { key: 'stream', label: 'Streams / Sections' },
    { key: 'student_status', label: 'Student Statuses' },
  ];

  readonly assessmentWeightSum = computed(() =>
    (this.lists()?.assessment_types ?? []).reduce((sum, a) => sum + (a.active ? a.default_weight : 0), 0)
  );

  async ngOnInit(): Promise<void> {
    await this.loadAll();
  }

  async loadAll(): Promise<void> {
    this.loading.set(true);
    this.error.set(null);
    try {
      const [settings, lists, users, mpesaCfg, commsCfg] = await Promise.all([
        this.api.settingsGetAll(),
        this.api.adminListsGet(),
        this.api.usersList().catch(() => []),
        this.api.mpesaConfigGet().catch(() => null),
        this.api.commsConfigGet().catch(() => null),
      ]);
      this.settings = { ...settings };
      this.demoDate = settings['demo_today'] || '';
      this.lists.set(lists);
      this.users.set(users);
      this.mpesaConfig.set(mpesaCfg);
      this.commsConfig.set(commsCfg);
    } catch (err) {
      this.error.set(extractError(err));
    } finally {
      this.loading.set(false);
    }
  }

  async saveGeneralSettings(): Promise<void> {
    this.saving.set(true);
    this.error.set(null);
    this.notice.set(null);
    try {
      const updated = await this.api.settingsUpdate(this.settings);
      this.settings = { ...updated };
      this.mpesaConfig.set(await this.api.mpesaConfigGet().catch(() => null));
      await this.state.refreshShell();
      this.notice.set('Settings saved.');
    } catch (err) {
      this.error.set(extractError(err));
    } finally {
      this.saving.set(false);
    }
  }

  async chooseLogo(): Promise<void> {
    const path = await this.api.pickImageFile();
    if (!path) return;
    try {
      await this.api.schoolLogoSet(path);
      await this.state.refreshShell();
      this.notice.set('School logo updated.');
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async choosePicturesFolder(): Promise<void> {
    const folder = await this.api.pickFolder('Select Learner Pictures Folder');
    if (!folder) return;
    this.settings['pictures_folder'] = folder;
  }

  async applyDemoClock(): Promise<void> {
    this.error.set(null);
    try {
      await this.api.clockSetOverride(this.demoDate || null);
      await this.state.refreshShell();
      this.notice.set(`Demo clock set to ${this.demoDate || 'system date'}.`);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async saveUser(): Promise<void> {
    this.error.set(null);
    this.notice.set(null);
    try {
      await this.api.userSave({
        username: this.userForm.username,
        display_name: this.userForm.display_name,
        role: this.userForm.role,
        password: this.userForm.password,
        active: true,
      });
      this.userForm = { username: '', display_name: '', role: 'teacher', password: '' };
      this.users.set(await this.api.usersList());
      this.notice.set('User created.');
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async toggleUserActive(u: UserDto): Promise<void> {
    try {
      await this.api.userSetActive(u.id, !u.active);
      this.users.set(await this.api.usersList());
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async saveMpesaSecrets(): Promise<void> {
    this.error.set(null);
    this.notice.set(null);
    try {
      await this.api.mpesaSecretsSave(
        this.mpesaSecrets.consumerKey,
        this.mpesaSecrets.consumerSecret,
        this.mpesaSecrets.passkey
      );
      this.mpesaSecrets = { consumerKey: '', consumerSecret: '', passkey: '' };
      this.mpesaConfig.set(await this.api.mpesaConfigGet().catch(() => null));
      this.notice.set('M-Pesa API credentials saved to OS keyring.');
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async clearMpesaSecrets(): Promise<void> {
    this.error.set(null);
    this.notice.set(null);
    try {
      await this.api.mpesaSecretsClear();
      this.mpesaConfig.set(await this.api.mpesaConfigGet().catch(() => null));
      this.notice.set('M-Pesa API credentials removed from OS keyring.');
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async saveCommsSecret(channel: 'smtp' | 'whatsapp' | 'sms'): Promise<void> {
    const val = this.commsSecrets[channel];
    if (!val.trim()) return;
    this.error.set(null);
    this.notice.set(null);
    try {
      await this.api.commsSecretSave(channel, val);
      this.commsSecrets[channel] = '';
      this.commsConfig.set(await this.api.commsConfigGet().catch(() => null));
      this.notice.set(`Saved ${channel.toUpperCase()} credential to OS keyring.`);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async clearCommsSecret(channel: 'smtp' | 'whatsapp' | 'sms'): Promise<void> {
    this.error.set(null);
    this.notice.set(null);
    try {
      await this.api.commsSecretClear(channel);
      this.commsConfig.set(await this.api.commsConfigGet().catch(() => null));
      this.notice.set(`Removed ${channel.toUpperCase()} credential from OS keyring.`);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  lookupItems(category: string) {
    return (this.lists()?.lookup_items ?? []).filter((i) => i.category === category);
  }

  sumFees(fees: { amount_minor: number }[]): number {
    return fees.reduce((acc, f) => acc + f.amount_minor, 0);
  }

  formatMoney(minor: number): string {
    const sym = this.settings['currency_symbol'] || '$';
    const dec = Number(this.settings['currency_decimals'] ?? '0');
    const major = minor / 100;
    return `${sym}${major.toLocaleString(undefined, {
      minimumFractionDigits: dec,
      maximumFractionDigits: dec,
    })}`;
  }
}
