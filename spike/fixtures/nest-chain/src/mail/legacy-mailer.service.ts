import { Injectable } from '@nestjs/common';
import { TemplateService } from './template.service';

@Injectable()
export class LegacyMailerService {
  constructor(private readonly templates: TemplateService) {}

  send(to: string): string {
    return this.templates.render(to);
  }
}
