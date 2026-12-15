import path from 'node:path';

const text = (value, name, max = 4096) => {
  if (typeof value !== 'string' || value.length === 0 || value.length > max || /[\0\r\n]/u.test(value)) {
    throw new Error(`Invalid ${name}`);
  }
  return value;
};
const positiveId = (value, name) => {
  if (!Number.isSafeInteger(value) || value < 1) throw new Error(`Invalid ${name}`);
  return String(value);
};
const absolutePath = (value, name) => {
  const candidate = text(value, name);
  if (!path.isAbsolute(candidate)) throw new Error(`${name} must be absolute`);
  return path.normalize(candidate);
};
const databaseArgs = (database) => ['--database', absolutePath(database, 'application database path')];

export function operationArgs(operation, rawPayload, database) {
  const payload = rawPayload && typeof rawPayload === 'object' ? rawPayload : {};
  switch (operation) {
    case 'cases.list': return ['cases', 'list', ...databaseArgs(database)];
    case 'cases.create': {
      const args = ['cases', 'create', text(payload.name, 'case name', 160), ...databaseArgs(database)];
      if (payload.description) args.push('--description', text(payload.description, 'description', 2000));
      return args;
    }
    case 'cases.snapshot': return ['cases', 'snapshot', positiveId(payload.caseId, 'case id'), ...databaseArgs(database)];
    case 'devices.list': return ['devices'];
    case 'image.inspect': return ['inspect', absolutePath(payload.image, 'image path')];
    case 'filesystem.inspect': return ['filesystem', 'inspect', absolutePath(payload.image, 'image path')];
    case 'filesystem.deleted': return ['filesystem', 'deleted', absolutePath(payload.image, 'image path')];
    case 'lab.generate': return ['lab', 'generate', '--root', absolutePath(payload.root, 'laboratory path')];
    case 'lab.run': return ['lab', 'run', '--root', absolutePath(payload.root, 'laboratory path')];
    case 'lab.report': return ['lab', 'report', '--root', absolutePath(payload.root, 'laboratory path')];
    case 'scan.run': {
      const mediaType = text(payload.mediaType ?? 'all', 'media type', 8);
      if (!['all', 'jpeg', 'png', 'mp4', 'heic'].includes(mediaType)) throw new Error('Invalid media type');
      const maxMib = Number(payload.maxMib ?? 256);
      if (!Number.isSafeInteger(maxMib) || maxMib < 1 || maxMib > 4096) throw new Error('Invalid maximum candidate size');
      const args = ['scan', absolutePath(payload.image, 'image path'), '--type', mediaType, '--output', absolutePath(payload.output, 'output path'), '--max-mib', String(maxMib), ...databaseArgs(database)];
      if (payload.caseId) args.push('--case-id', positiveId(payload.caseId, 'case id'));
      return args;
    }
    case 'acquire.run': {
      if (payload.authorize !== true) throw new Error('Explicit acquisition authorization is required');
      const args = ['acquire', '--destination', absolutePath(payload.destination, 'destination path'), '--authorize', ...databaseArgs(database)];
      if (payload.device) args.push('--device', text(payload.device, 'device id', 512));
      if (payload.caseId) args.push('--case-id', positiveId(payload.caseId, 'case id'));
      return args;
    }
    default: throw new Error('Operation is not allowed');
  }
}

export function resolveCli(root, override) {
  if (override) return path.resolve(override);
  return path.resolve(root, 'target', 'debug', process.platform === 'win32' ? 'openrecover.exe' : 'openrecover');
}
