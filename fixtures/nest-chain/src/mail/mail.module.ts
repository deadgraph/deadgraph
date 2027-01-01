import { Module } from '@nestjs/common';
import { LegacyMailerService } from './legacy-mailer.service';
import { TemplateService } from './template.service';

@Module({ providers: [LegacyMailerService, TemplateService], exports: [TemplateService] })
export class MailModule {}
