import type {
	IAuthenticateGeneric,
	Icon,
	ICredentialTestRequest,
	ICredentialType,
	INodeProperties,
} from 'n8n-workflow';

export class TrackletApi implements ICredentialType {
	name = 'trackletApi';

	displayName = 'Tracklet API';

	icon: Icon = { light: 'file:tracklet.svg', dark: 'file:tracklet.dark.svg' };

	documentationUrl =
		'https://github.com/Deuspheara/tracklet/tree/main/apps/automations/n8n#credentials';

	properties: INodeProperties[] = [
		{
			displayName: 'Server URL',
			name: 'serverUrl',
			type: 'string',
			default: 'https://tracklet.tavren.app',
			placeholder: 'https://tracklet.example.com',
			description: 'Where Tracklet runs. Change it only if your team hosts its own server.',
			required: true,
		},
		{
			displayName: 'API Key',
			name: 'apiKey',
			type: 'string',
			typeOptions: { password: true },
			default: '',
			required: true,
			description:
				'In Tracklet: Settings → API tokens → “Key for an automation tool”. The key reaches one workspace.',
		},
	];

	authenticate: IAuthenticateGeneric = {
		type: 'generic',
		properties: {
			headers: {
				Authorization: '=Bearer {{$credentials.apiKey}}',
			},
		},
	};

	test: ICredentialTestRequest = {
		request: {
			baseURL: '={{$credentials.serverUrl.replace(new RegExp("/+$"), "")}}',
			url: '/api/v1/me',
			method: 'GET',
		},
	};
}
