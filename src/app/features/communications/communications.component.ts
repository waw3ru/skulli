import { Component, ElementRef, OnInit, ViewChild, computed, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { TauriApiService, extractError } from '../../core/tauri-api.service';
import {
  CommsChannel,
  CommsConfigSummary,
  EmailTemplateDto,
  OutboxItem,
  RenderedMessagePreview,
} from '../../core/models';

type CommsTab = 'compose' | 'templates' | 'outbox';

@Component({
  selector: 'app-communications',
  standalone: true,
  imports: [FormsModule],
  template: `
    <div class="page">
      <div class="page-head">
        <div>
          <h1>Communications</h1>
          <p class="subtitle">Multi-channel guardian messaging via Email (SMTP), WhatsApp Cloud API, and SMS.</p>
        </div>
        <div class="channel-pills">
          <span class="badge" [class.badge-green]="cfg()?.smtp?.host && cfg()?.smtp?.has_password" [class.badge-muted]="!(cfg()?.smtp?.host && cfg()?.smtp?.has_password)">
            SMTP {{ cfg()?.smtp?.host && cfg()?.smtp?.has_password ? 'Ready' : 'Offline' }}
          </span>
          <span class="badge" [class.badge-green]="cfg()?.whatsapp?.enabled && cfg()?.whatsapp?.has_token" [class.badge-muted]="!(cfg()?.whatsapp?.enabled && cfg()?.whatsapp?.has_token)">
            WhatsApp {{ cfg()?.whatsapp?.enabled && cfg()?.whatsapp?.has_token ? 'Ready' : 'Offline' }}
          </span>
          <span class="badge" [class.badge-green]="cfg()?.sms?.enabled && cfg()?.sms?.has_api_key" [class.badge-muted]="!(cfg()?.sms?.enabled && cfg()?.sms?.has_api_key)">
            SMS {{ cfg()?.sms?.enabled && cfg()?.sms?.has_api_key ? 'Ready' : 'Offline' }}
          </span>
        </div>
      </div>

      @if (error()) {
        <div class="banner banner-error" role="alert">{{ error() }}</div>
      }
      @if (notice()) {
        <div class="banner banner-success" role="status">{{ notice() }}</div>
      }

      <div class="tabs" role="tablist">
        <button type="button" role="tab" [attr.aria-selected]="tab() === 'compose'" [class.active]="tab() === 'compose'" (click)="tab.set('compose')">
          Compose & Preview
        </button>
        <button type="button" role="tab" [attr.aria-selected]="tab() === 'templates'" [class.active]="tab() === 'templates'" (click)="tab.set('templates')">
          Templates
        </button>
        <button type="button" role="tab" [attr.aria-selected]="tab() === 'outbox'" [class.active]="tab() === 'outbox'" (click)="tab.set('outbox'); loadOutbox()">
          Outbox & Delivery ({{ outbox().length }})
        </button>
      </div>

      @switch (tab()) {
        @case ('compose') {
          <div class="compose-grid">
            <section class="card form-stack">
              <h2>1. Choose Channel, Audience & Template</h2>
              <div class="field">
                <label for="c-channel">Channel</label>
                <select id="c-channel" [(ngModel)]="channel">
                  <option value="email">Email (SMTP)</option>
                  <option value="whatsapp">WhatsApp Cloud API</option>
                  <option value="sms">SMS (Africa's Talking)</option>
                </select>
              </div>
              <div class="field">
                <label for="c-aud">Audience</label>
                <select id="c-aud" [(ngModel)]="audience">
                  <option value="absent_today">Today's Absentees</option>
                  <option value="at_risk">At-Risk Learners</option>
                  <option value="overdue_fees">Overdue Fees</option>
                </select>
              </div>
              <div class="field">
                <label for="c-tpl">Template</label>
                <select id="c-tpl" [(ngModel)]="templateKey">
                  @for (t of templates(); track t.key) {
                    <option [value]="t.key">{{ t.label }}</option>
                  }
                </select>
              </div>
              <button type="button" class="btn btn-primary" (click)="buildPreview()" [disabled]="busy()">
                {{ busy() ? 'Building…' : 'Preview Messages' }}
              </button>
              <p class="hint">Skulli never sends without your confirmation. Preview renders tags for every recipient first.</p>
            </section>

            <section class="card">
              <div class="card-head">
                <h2>2. Preview ({{ previews().length }} recipients)</h2>
                @if (previews().length > 0) {
                  <button type="button" class="btn btn-primary btn-sm" (click)="openConfirmDialog()">
                    Queue {{ sendableCount() }} Message(s)
                  </button>
                }
              </div>

              @if (previews().length === 0) {
                <p class="empty">Select a channel, audience, and template, then click <strong>Preview Messages</strong>.</p>
              } @else {
                <div class="preview-list">
                  @for (p of previews(); track p.learner_id) {
                    <article class="preview-item" [class.has-warn]="p.warning">
                      <div class="p-head">
                        <strong>{{ p.learner_name }} ({{ p.class_code }})</strong>
                        <span class="muted">
                          {{ channel === 'email' ? p.recipient_email : p.recipient_phone || 'No phone' }}
                        </span>
                      </div>
                      @if (p.warning) {
                        <span class="badge badge-amber">{{ p.warning }}</span>
                      }
                      @if (channel === 'email') {
                        <div class="p-subj">Subject: {{ p.subject }}</div>
                      }
                      <pre class="p-body">{{ p.body }}</pre>
                    </article>
                  }
                </div>
              }
            </section>
          </div>
        }

        @case ('templates') {
          <section class="card stack">
            <div class="card-head">
              <h2>Message Templates</h2>
              <span class="hint">Tags: <code>{{ tagsList }}</code></span>
            </div>
            @for (t of templates(); track t.key) {
              <div class="tpl-card">
                <div class="tpl-head">
                  <strong>{{ t.label }}</strong>
                  <button type="button" class="btn btn-secondary btn-sm" (click)="saveTemplate(t)">Save Template</button>
                </div>
                <div class="field">
                  <label>Subject (used for Email)</label>
                  <input [(ngModel)]="t.subject" />
                </div>
                <div class="field">
                  <label>Body</label>
                  <textarea rows="5" [(ngModel)]="t.body"></textarea>
                </div>
              </div>
            }
          </section>
        }

        @case ('outbox') {
          <section class="card">
            <div class="card-head">
              <h2>Outbox & Delivery Status</h2>
              <button type="button" class="btn btn-secondary btn-sm" (click)="loadOutbox()">Refresh</button>
            </div>
            @if (outbox().length === 0) {
              <p class="empty">No queued or sent messages yet.</p>
            } @else {
              <div class="table-wrap" tabindex="0" role="region" aria-label="Message outbox">
                <table class="data-table">
                  <thead>
                    <tr>
                      <th>Channel</th>
                      <th>Recipient</th>
                      <th>Subject / Preview</th>
                      <th>Status</th>
                      <th></th>
                    </tr>
                  </thead>
                  <tbody>
                    @for (item of outbox(); track item.id) {
                      <tr>
                        <td><span class="badge badge-plum">{{ item.channel }}</span></td>
                        <td>
                          <div><strong>{{ item.learner_name || '—' }}</strong></div>
                          <div class="muted small">{{ item.channel === 'email' ? item.recipient_email : item.recipient_phone }}</div>
                        </td>
                        <td>
                          <div class="small"><strong>{{ item.subject || item.template_key }}</strong></div>
                          @if (item.error_message) {
                            <div class="err-text">{{ item.error_message }}</div>
                          }
                        </td>
                        <td>
                          <span class="badge"
                            [class.badge-green]="item.status === 'sent'"
                            [class.badge-red]="item.status === 'failed'"
                            [class.badge-amber]="item.status === 'pending'">
                            {{ item.status }}
                          </span>
                        </td>
                        <td class="num nowrap">
                          @if (item.status !== 'sent') {
                            <button type="button" class="btn btn-primary btn-xs" (click)="sendItem(item)">
                              {{ item.status === 'failed' ? 'Retry' : 'Send' }}
                            </button>
                            <button type="button" class="btn btn-secondary btn-xs" (click)="deleteItem(item)">Delete</button>
                          }
                        </td>
                      </tr>
                    }
                  </tbody>
                </table>
              </div>
            }
          </section>
        }
      }

      <dialog #confirmDialog class="modal-dialog">
        <h3>Confirm Queue & Dispatch</h3>
        <p>You are about to queue <strong>{{ sendableCount() }}</strong> {{ channel.toUpperCase() }} message(s) in the Outbox. You can send them now or review them first in Outbox.</p>
        <div class="dialog-actions">
          <button type="button" class="btn btn-secondary" (click)="confirmDialog.close()">Cancel</button>
          <button type="button" class="btn btn-secondary" (click)="confirmDialog.close(); queueOnly()">Queue Only</button>
          <button type="button" class="btn btn-primary" (click)="confirmDialog.close(); queueAndSend()">Queue & Send Now</button>
        </div>
      </dialog>
    </div>
  `,
  styles: `
    .page { display: flex; flex-direction: column; gap: 1rem; }
    .page-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 1rem; flex-wrap: wrap; }
    h1 { margin: 0; font-size: 1.4rem; color: var(--plum-900); }
    h2 { margin: 0 0 0.65rem; font-size: 1rem; color: var(--plum-900); }
    .subtitle { margin: 0.15rem 0 0; color: var(--ink-500); font-size: 0.86rem; }
    .channel-pills { display: flex; gap: 0.4rem; flex-wrap: wrap; }
    .tabs { display: flex; gap: 0.35rem; border-bottom: 1px solid var(--border); padding-bottom: 0.45rem; }
    .tabs button { background: transparent; border: 1px solid transparent; border-radius: var(--radius-sm); padding: 0.45rem 0.85rem; font-weight: 600; color: var(--ink-600); cursor: pointer; }
    .tabs button.active { background: var(--plum-800); color: #fff; }
    .compose-grid { display: grid; grid-template-columns: 320px 1fr; gap: 1rem; align-items: start; }
    .form-stack { display: flex; flex-direction: column; gap: 0.75rem; }
    .card-head { display: flex; justify-content: space-between; align-items: center; gap: 0.5rem; margin-bottom: 0.5rem; flex-wrap: wrap; }
    .preview-list { display: flex; flex-direction: column; gap: 0.65rem; max-height: 540px; overflow: auto; }
    .preview-item { border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.65rem 0.8rem; background: #fff; }
    .preview-item.has-warn { border-color: #d97706; background: #fffbeb; }
    .p-head { display: flex; justify-content: space-between; gap: 0.5rem; font-size: 0.84rem; margin-bottom: 0.25rem; }
    .p-subj { font-size: 0.8rem; font-weight: 600; color: var(--plum-800); margin-bottom: 0.25rem; }
    .p-body { margin: 0.25rem 0 0; white-space: pre-wrap; font-family: inherit; font-size: 0.8rem; color: var(--ink-700); }
    .stack { display: flex; flex-direction: column; gap: 1rem; }
    .tpl-card { border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 0.8rem; display: flex; flex-direction: column; gap: 0.55rem; }
    .tpl-head { display: flex; justify-content: space-between; align-items: center; }
    .hint { font-size: 0.76rem; color: var(--ink-500); margin: 0; }
    .empty { color: var(--ink-500); font-size: 0.86rem; }
    .muted { color: var(--ink-500); }
    .small { font-size: 0.74rem; }
    .err-text { color: #b42318; font-size: 0.74rem; margin-top: 0.15rem; }
    .nowrap { white-space: nowrap; }
    .btn-xs { padding: 0.22rem 0.5rem; font-size: 0.74rem; }
    .table-wrap { max-height: 520px; overflow: auto; }
    .modal-dialog { border: 1px solid var(--border); border-radius: var(--radius-md); padding: 1.15rem 1.25rem; max-width: 440px; width: 92vw; }
    .dialog-actions { display: flex; justify-content: flex-end; gap: 0.5rem; margin-top: 1rem; }
    @media (max-width: 960px) { .compose-grid { grid-template-columns: 1fr; } }
  `,
})
export class CommunicationsComponent implements OnInit {
  private readonly api = inject(TauriApiService);

  @ViewChild('confirmDialog') confirmDialog?: ElementRef<HTMLDialogElement>;

  readonly tab = signal<CommsTab>('compose');
  readonly busy = signal(false);
  readonly error = signal<string | null>(null);
  readonly notice = signal<string | null>(null);

  readonly cfg = signal<CommsConfigSummary | null>(null);
  readonly templates = signal<EmailTemplateDto[]>([]);
  readonly previews = signal<RenderedMessagePreview[]>([]);
  readonly outbox = signal<OutboxItem[]>([]);

  channel: CommsChannel = 'email';
  audience: 'absent_today' | 'at_risk' | 'overdue_fees' = 'absent_today';
  templateKey = 'absent';

  readonly tagsList = '{Guardian} {First} {Last} {Class} {Date} {Term} {Details} {Balance} {Overdue} {Due} {School} {Contact}';
  readonly sendableCount = computed(() =>
    this.previews().filter((p) => !p.warning).length
  );

  async ngOnInit(): Promise<void> {
    await Promise.all([this.loadConfig(), this.loadTemplates(), this.loadOutbox()]);
  }

  async loadConfig(): Promise<void> {
    this.cfg.set(await this.api.commsConfigGet().catch(() => null));
  }

  async loadTemplates(): Promise<void> {
    try {
      const tpls = await this.api.commsTemplatesList();
      this.templates.set(tpls);
      if (tpls.length && !tpls.some((t) => t.key === this.templateKey)) {
        this.templateKey = tpls[0].key;
      }
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async loadOutbox(): Promise<void> {
    try {
      this.outbox.set(await this.api.commsOutboxList(100));
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async buildPreview(): Promise<void> {
    this.busy.set(true);
    this.error.set(null);
    this.notice.set(null);
    try {
      const list = await this.api.commsPreviewAudience({
        audience: this.audience,
        channel: this.channel,
        template_key: this.templateKey,
      });
      this.previews.set(list);
    } catch (err) {
      this.error.set(extractError(err));
    } finally {
      this.busy.set(false);
    }
  }

  openConfirmDialog(): void {
    this.confirmDialog?.nativeElement.showModal();
  }

  private async enqueue(): Promise<OutboxItem[]> {
    const items = this.previews()
      .filter((p) => !p.warning)
      .map((p) => ({
        learner_id: p.learner_id,
        recipient_email: p.recipient_email,
        recipient_phone: p.recipient_phone,
        subject: p.subject,
        body: p.body,
      }));
    if (!items.length) {
      throw new Error('No recipients have a valid contact for the selected channel.');
    }
    return this.api.commsQueueMessages({
      channel: this.channel,
      template_key: this.templateKey,
      items,
    });
  }

  async queueOnly(): Promise<void> {
    this.error.set(null);
    try {
      const queued = await this.enqueue();
      this.notice.set(`Queued ${queued.length} ${this.channel} message(s) in Outbox.`);
      await this.loadOutbox();
      this.tab.set('outbox');
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async queueAndSend(): Promise<void> {
    this.error.set(null);
    try {
      const queued = await this.enqueue();
      const results = await this.api.commsSendPendingBatch(queued.map((q) => q.id));
      const sent = results.filter((r) => r.status === 'sent').length;
      const failed = results.filter((r) => r.status === 'failed').length;
      this.notice.set(`Dispatch complete: ${sent} sent, ${failed} failed (check Outbox for details).`);
      await this.loadOutbox();
      this.tab.set('outbox');
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async saveTemplate(t: EmailTemplateDto): Promise<void> {
    this.error.set(null);
    try {
      await this.api.commsTemplateSave(t.key, t.subject, t.body);
      this.notice.set(`Saved template '${t.label}'.`);
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async sendItem(item: OutboxItem): Promise<void> {
    this.error.set(null);
    try {
      const updated = await this.api.commsSendOutboxItem(item.id);
      this.notice.set(
        updated.status === 'sent'
          ? `Sent ${item.channel} message #${item.id}.`
          : `Failed: ${updated.error_message || 'Unknown error'}`
      );
      await this.loadOutbox();
    } catch (err) {
      this.error.set(extractError(err));
    }
  }

  async deleteItem(item: OutboxItem): Promise<void> {
    try {
      await this.api.commsOutboxDelete(item.id);
      await this.loadOutbox();
    } catch (err) {
      this.error.set(extractError(err));
    }
  }
}
